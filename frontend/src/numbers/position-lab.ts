import { TrialSession } from '../rules/trial-session'
import { localTable } from '../play/local'
import { eventLabel } from '../play/draft'
import type { Active, Position } from '../play/api'
import type { Action, MoveRecord, Review, View } from '../rules/types'
import { puzzleNotation, type Proof } from './learn'
import { zoneName, type Recording } from './position'

export type Plan = Pick<Proof, 'line' | 'winner' | 'winning'> & {
  saved?: Recording
  origin?: 'compared' | 'study' | 'sheet'
  alternative?: MoveRecord[]
}

export function storedPlan(saved: Recording): Plan {
  return { line: saved.log.map((m) => m.action), winner: null, winning: [], saved }
}

export type Line = {
  log: MoveRecord[]
  winRates: number[]
  hands: number[]
  winner?: number
}

export function line(review: Review): Line {
  return {
    log: review.view.log,
    winRates: review.winRates,
    hands: review.view.hands.map((h) => h.length),
    winner: review.view.rank[0],
  }
}

// Compare the declaration and game effects independently of JSON key order.
function declarationId(m: MoveRecord) {
  const a = m.action
  return JSON.stringify([
    m.seat,
    a.type,
    a.cards,
    a.jokers ?? [],
    a.factors?.map((f) => [f.cards, f.exponent]) ?? [],
  ])
}

export function splitPoint(a: MoveRecord[], b: MoveRecord[]) {
  const count = Math.min(a.length, b.length)
  for (let i = 0; i < count; i++) {
    if (declarationId(a[i]) !== declarationId(b[i])) return i
  }
  return count
}

function sameResult(actual: MoveRecord[], expected: MoveRecord[]) {
  if (actual.length !== expected.length || splitPoint(actual, expected) !== expected.length)
    return false
  return actual.every((a, i) => {
    const b = expected[i]
    return (
      a.value === b.value &&
      a.penalty === b.penalty &&
      (b.giveTo == null || a.giveTo === b.giveTo) &&
      a.drawTo === b.drawTo &&
      (a.drawCount ?? 0) === (b.drawCount ?? 0) &&
      (a.drawRequested ?? 0) === (b.drawRequested ?? 0) &&
      a.clear === b.clear &&
      a.revolution === b.revolution &&
      a.out === b.out &&
      a.drawn.join(' ') === b.drawn.join(' ')
    )
  })
}

export function label(move: MoveRecord, classic = false) {
  const a = move.action
  if (a.type === 'draw') return move.drawn.join('') + 'を引く'
  if (a.type === 'pass') return 'パス'
  if (a.type === 'give') return a.cards?.join('') + 'を渡す'
  if (a.type === 'discard') return a.cards?.join('') + 'を捨てる'
  if (classic && a.type === 'play') return puzzleNotation(a, true)
  return move.text
}

// Consecutive actions may belong to the same person (draw, cut, etc.).
// Infer neither the actor nor the cards drawn from the action number.
export function excerpt(log: MoveRecord[], classic: boolean) {
  return log
    .map((m, i) => {
      const play = m.action.type === 'play'
      const action = play ? puzzleNotation(m.action, classic) : label(m, classic)
      const event = play ? eventLabel(m) : ''
      const drawn = m.penalty && m.drawn.length ? '　' + m.drawn.join(' ') : ''
      const effect = event ? '（' + event + drawn + '）' : ''
      return i + 1 + '手目　' + zoneName(m.seat) + '　' + action + effect
    })
    .join('\n')
}

export class PositionLab extends TrialSession {
  async start(start: Position) {
    return this.ask<{ view: View }>('position', { ...start, seed: 57 })
  }

  // Reference actions are tied to their original seats. Timeouts and exits
  // can only be replayed as recorded events in the score sheet reader,
  // never as suggested decisions when trying out a different ruleset.
  async compare(
    position: Position,
    log: Pick<MoveRecord, 'seat' | 'action'>[],
    options?: { recordedEvents?: boolean; progress?: (n: number) => void },
  ) {
    let { view } = await this.start(position)
    const counts = [view.hands.map((h) => h.length)]
    let stopped = ''
    for (const [index, record] of log.entries()) {
      const { action, seat } = record
      if (view.finished) stopped = 'この手の前に終局しました。'
      else if (view.turn !== seat) stopped = zoneName(view.turn) + 'の手番に変わりました。'
      else if (!options?.recordedEvents && (action.type === 'leave' || action.type === 'timeout'))
        stopped = '途中退出や時間切れの前で照合を止めました。'
      if (stopped) break
      try {
        const next = await this.ask<{ view: View }>('action', { index, action })
        view = next.view
        counts.push(view.hands.map((h) => h.length))
        options?.progress?.(index + 1)
      } catch (e) {
        if (this.lost) throw e
        stopped = (e as Error).message
        break
      }
    }
    // The live view masks opponents' private draws. Only use the separate
    // analysis view, reconstructed from the confirmed prefix.
    const checked = view.log.length ? (await this.ask<Review>('analyze')).view.log : []
    return { checked, stopped, counts }
  }

  private async advance(index: number, line: Action[], progress: (n: number) => void) {
    while (index < line.length) {
      const actions = line.slice(index, index + 32)
      await this.ask('replay', { index, actions })
      index += actions.length
      progress(index)
    }
  }

  async replay(proof: Plan, progress: (n: number) => void) {
    await this.advance(0, proof.line, progress)
    const end = line(await this.ask<Review>('analyze'))
    if (
      end.log.length !== proof.line.length ||
      (proof.winner !== null && end.winner !== proof.winner)
    )
      throw new Error('検証結果を再現できません。編集に戻り、局面を検証し直してください。')
    if (proof.saved && !sameResult(end.log, proof.saved.log))
      throw new Error(
        '保存した手順と再生結果が異なります。編集に戻って初期配置から試してください。',
      )
    await this.ask('seek', { index: proof.saved?.cursor ?? 0 })
    return end
  }

  async follow(current: MoveRecord[], target: MoveRecord[], progress: (n: number) => void) {
    const first = splitPoint(current, target)
    if (first < current.length) await this.ask('seek', { index: first })
    await this.advance(
      first,
      target.map((move) => move.action),
      progress,
    )
  }
}

// Reuse the live hand controls, including joker declarations, manual order,
// custom bases and extra actions. All other room features remain unavailable.
export function activeRoom(view: View, setup: Position): Active {
  const room = localTable(
    view,
    setup.settings,
    setup.hands.map((_, i) => zoneName(i)),
    '局面の検討',
  )
  room.practice = true
  room.config.first = setup.turn
  return room
}

export function snapshot(setup: Position, current: Review): Position {
  const { view, deck } = current
  if (view.finished || view.rank.length || view.left.length || view.hands.some((h) => !h.length)) {
    throw new Error('上がった席があるため保存できません。上がる前の手に戻してください。')
  }
  return {
    settings: setup.settings,
    hands: view.hands,
    deck,
    field: view.field,
    turn: view.turn,
    revolution: view.revolution,
  }
}
