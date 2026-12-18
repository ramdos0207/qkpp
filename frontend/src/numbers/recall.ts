import { factorText, factorLevels } from '../rules/expression'
import type { Action } from '../rules/types'
import { beatsField } from '../play/draft'
import { compute, type NumberResult, type Request, type Verification } from './compute'
import { digits, factors, sequence } from './notation'
import { questions, topics, type Course, type Question, type Topic } from './recall-cards'

export type RecordOfStudy = Record<string, { at: number; first: boolean }>
export type Result = {
  task: Question
  submitted?: string
  first: boolean
  misses: number
  hint: boolean
}
export type Judgment =
  { valid: true; text: string; number: string } | { valid: false; message: string }
type Calculate = <T>(request: Request) => Promise<T>

// Five short turns. Start with unseen hands, then those missed last time.
// A mixed round always has one exercise from each subject.
export function selectRound(course: Course, history: RecordOfStudy, mistakesOnly = false) {
  const ordered = (topic: Topic) =>
    questions
      .filter((q) => q.topic === topic && (!mistakesOnly || history[q.id]?.first === false))
      .sort((a, b) => {
        const left = history[a.id]
        const right = history[b.id]
        if (!left || !right) return Number(!!left) - Number(!!right)
        return Number(left.first) - Number(right.first) || left.at - right.at
      })
  if (course !== 'mix') return ordered(course).slice(0, 5)
  const groups = (Object.keys(topics) as Topic[]).map(ordered)
  return groups.flatMap((group) => group.slice(0, 1))
}

function stronger(q: Question, number: string) {
  return beatsField(number, digits(q.field), q.topic === 'reverse')
}

export async function examples(q: Question, math: Calculate = compute) {
  // The hand search returns a representative for each value. A lesson may
  // deliberately highlight another spelling of the same value (AK or J3).
  const found = await math<{ partial: boolean; moves: { number: string; text: string }[] }>({
    op: 'hand',
    input: q.hand,
    count: q.field.length,
  })
  const moves = found.moves.filter((m) => stronger(q, m.number)).map((m) => m.text)
  if (found.partial || !moves.length)
    throw new Error('出せる手を確認できませんでした。問題を開き直してください。')
  return Array.from(new Set([q.example, ...moves]))
}

function invalid(message: string): Judgment {
  return { valid: false, message }
}

/** Check the actual declaration, never membership in the examples list.
 * The fixed exercises contain no jokers. In particular, the right side of
 * an equation consumes cards but never counts towards the field width.
 */
export async function judge(
  q: Question,
  action: Action,
  math: Calculate = compute,
): Promise<Judgment> {
  const left = sequence(action.cards ?? [])
  const parts = action.factors ?? []
  const rhs = factorText(parts, sequence)
  const text = left + (parts.length ? '=' + rhs : '')
  const number = digits(left)
  if (action.type !== 'play' || action.jokers?.length)
    return invalid('手札を選び、出す順に並べてください。')
  if (leftover(q.hand, text) === null) return invalid('手札にない札です。選び直してください。')
  if (left.length !== q.field.length) {
    const what = parts.length ? '等号の左側' : '出す札'
    return invalid(
      what + 'は' + left.length + '枚です。場と同じ' + q.field.length + '枚にしてください。',
    )
  }
  if (!stronger(q, number)) {
    const rule = q.topic === 'reverse' ? '革命中です。' : ''
    const order = q.topic === 'reverse' ? '小さい' : '大きい'
    return invalid(
      rule +
        number +
        'では返せません。' +
        digits(q.field) +
        'より' +
        order +
        '数を作ってください。',
    )
  }
  if (parts.length) {
    if (parts.some((p) => !p.cards.length)) return invalid('右辺に素因数を選んでください。')
    for (const part of parts) {
      let power = 1
      for (const level of factorLevels(part).slice(1).reverse()) {
        const n = Number(digits(sequence(level)))
        if (n < 2) return invalid('指数は各段を2以上にしてください。')
        power = n ** power
        if (power > Math.log2(Number(number)))
          return invalid('指数が大きすぎます。2の累乗でも左辺を超えてしまいます。')
      }
    }
    const result = await math<Verification>({ op: 'check', input: text })
    if (result.invalid.length)
      return invalid(
        result.invalid.join('・') + 'は素数ではありません。右辺の因数はすべて素数にしてください。',
      )
    if (!result.valid)
      return invalid(
        '右辺は' + result.product + 'です。2個以上の素因数を掛けて' + number + 'を作ってください。',
      )
  } else if (number !== '57' && number !== '1729') {
    const result = await math<NumberResult>({ op: 'number', input: number })
    if (!result.prime) {
      const detail = result.factors?.length ? '（' + factors(result.factors) + '）' : ''
      return invalid(
        number +
          'は合成数です' +
          detail +
          '。' +
          (q.topic === 'factors'
            ? '「分解する」から右辺も作ってください。'
            : '札か並び順を変えてみましょう。'),
      )
    }
  }
  return { valid: true, text, number }
}

// Remove one physical card per occurrence, including the exponent and factors.
export function leftover(hand: string, move: string) {
  for (const rank of move.replace(/[=*^]/g, '')) {
    if (!hand.includes(rank)) return null
    hand = hand.replace(rank, '')
  }
  return hand
}
