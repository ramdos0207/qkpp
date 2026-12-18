import type { Action, MoveRecord, View } from './types'
import { factorLevels } from './expression'
import type { TrialSession } from './trial-session'

export type Follow = {
  index: number
  steps: MoveRecord[]
  finished: boolean
  // A resignation can occur out of turn, so it cannot identify the next turn.
  nextSeat?: number
  rank?: number[]
}

type Report = {
  view: View
  round: number
  previous: number[]
  seed: number
  score: string
  length?: number
}

export type FollowResult = {
  report?: Report
  reason: string
  /** Absolute, zero-based index of the first changed or rejected move. */
  divergence?: number
  /** Number of moves applied in this batch, including a move with different effects. */
  done: number
}

function same<T>(before: T[] = [], after: T[] = []) {
  return before.length === after.length && before.every((value, i) => value === after[i])
}

function sameCards(before: string[] = [], after: string[] = []) {
  return (
    before.length === after.length &&
    before.every((card, i) => card === '?' || after[i] === '?' || card === after[i])
  )
}

function sameAction(a: Action, b: Action) {
  const left = a.factors ?? []
  const right = b.factors ?? []
  return (
    a.type === b.type &&
    sameCards(a.cards, b.cards) &&
    same(a.jokers, b.jokers) &&
    left.length === right.length &&
    left.every((factor, i) => {
      const a = factorLevels(factor)
      const b = factorLevels(right[i])
      return a.length === b.length && a.every((level, j) => sameCards(level, b[j]))
    })
  )
}

const seat = (n: number) => '席' + (n + 1)
const target = (n?: number) => (n == null ? 'なし' : seat(n))
const lead = (n?: number) => (n == null ? '通常の先手' : seat(n))
const difference = (label: string, before: string, after: string) =>
  label + 'が変わりました（本譜 ' + before + ' → 今回 ' + after + '）。'

function changed(a: MoveRecord, b: MoveRecord) {
  if (!sameAction(a.action, b.action)) return '使った札や宣言が本譜と異なります。'
  if (a.penalty !== b.penalty)
    return b.penalty ? '今回は誤宣言です。' : '本譜の誤宣言が今回は通りました。'
  if (a.value !== b.value) return '同じ札の判定値が本譜と異なります。'
  if (a.clear !== b.clear) return b.clear ? '今回は場が流れます。' : '今回は場が流れません。'
  if (a.out !== b.out) return b.out ? '今回はこの手で上がります。' : '今回はこの手で上がりません。'
  if (a.revolution !== b.revolution)
    return b.revolution ? '今回は革命中です。' : '今回は革命中ではありません。'
  if (a.leadTo !== b.leadTo) return difference('場が流れた後の先手', lead(a.leadTo), lead(b.leadTo))
  if (a.giveTo !== b.giveTo) return difference('渡す相手', target(a.giveTo), target(b.giveTo))
  if (a.drawTo !== b.drawTo)
    return difference('追加ドローの対象', target(a.drawTo), target(b.drawTo))
  if ((a.drawRequested ?? 0) !== (b.drawRequested ?? 0))
    return difference(
      '追加ドローの指定',
      (a.drawRequested ?? 0) + '枚',
      (b.drawRequested ?? 0) + '枚',
    )
  if ((a.drawCount ?? 0) !== (b.drawCount ?? 0))
    return difference('実際に追加で引く枚数', (a.drawCount ?? 0) + '枚', (b.drawCount ?? 0) + '枚')
  // The notation can contain private draws. Compare the count separately,
  // and only the card identities visible to both views.
  if (a.drawn.length !== b.drawn.length)
    return difference('山札から引く枚数', a.drawn.length + '枚', b.drawn.length + '枚')
  if (!sameCards(a.drawn, b.drawn)) return '山札から引いた札が本譜と異なります。'
  return ''
}

/** Advance the current trial one server-confirmed action at a time.
 * A rejected move leaves it at the previous position. A changed ruling stays
 * on screen so it can be inspected, undone or continued in the trial. */
export async function follow(trial: TrialSession, request: Follow): Promise<FollowResult> {
  const { index, steps, finished, nextSeat, rank } = request
  if (
    !Number.isSafeInteger(index) ||
    index < 0 ||
    !Array.isArray(steps) ||
    steps.length < 1 ||
    steps.length > 32
  )
    return { done: 0, reason: '本譜をたどる開始位置と手数（1〜32手）を確認してください。' }

  // Spectate is read-only. A seek here would silently rewind a changed table.
  let view = await trial.ask<View>('spectate')
  let report: Report | undefined
  let done = 0
  for (const expected of steps) {
    const at = index + done
    const stop = (why: string) => ({
      done,
      report,
      divergence: at,
      reason: at + 1 + '手目（' + seat(expected.seat) + '）　' + why,
    })
    if (view.log.length !== at) return stop('試し対局の手数が本譜と一致しません。')
    if (view.finished) return stop('試し対局はすでに終局しています。')
    if (expected.action.type !== 'leave' && expected.seat !== view.turn)
      return stop(difference('手番', seat(expected.seat), seat(view.turn)))

    let after: Report
    try {
      after = await trial.ask<Report>('action', {
        index: at,
        seat: expected.seat,
        action: expected.action,
      })
    } catch (e) {
      if (trial.lost) throw e
      return stop('この手を実行できません。' + (e as Error).message)
    }
    const actual = after.view.log[at]
    if (after.view.log.length !== at + 1 || actual?.seat !== expected.seat) {
      // Never leave the wrong player resigned in the active position.
      await trial.ask('seek', { index: at })
      return stop('この手を指定の席で再現できません。ページを再読み込みしてください。')
    }
    report = after
    view = after.view
    done++
    const reason = changed(expected, actual)
    if (reason) return stop(reason)
    const atEnd = done === steps.length
    if (view.finished !== (atEnd && finished))
      return stop(
        view.finished
          ? '本譜より早く終局しました。'
          : '本譜はここで終局しましたが、今回は続きます。',
      )
    if (view.finished) {
      if (rank && !same(rank, view.rank)) return stop('終局時の順位が本譜と異なります。')
    } else {
      const next = steps[done]
      const turn = atEnd ? nextSeat : next.action.type === 'leave' ? undefined : next.seat
      if (turn != null && turn !== view.turn)
        return stop(difference('次の手番', seat(turn), seat(view.turn)))
    }
  }
  return { done, report, reason: '' }
}
