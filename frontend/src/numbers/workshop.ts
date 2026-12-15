import type { Position } from '../play/api'
import { preset, type Action, type SystemRule, type View } from '../rules/types'
import { example } from './position-scenario'
import { parse } from './position'
import type { Checked } from './position-orders'
import type { PositionLab } from './position-lab'

export type Goal = '受理' | '拒否' | '誤宣言' | '誤宣言で1枚引く' | '場流し' | '革命'
export type Example = { action: Action; goal: Goal }
export type Exercise = {
  id: string
  title: string
  aim: string
  hint: string
  hand: string
  field: string
  options: SystemRule[]
  examples: Example[]
}

function test(cards: string, goal: Goal, ...terms: string[]): Example {
  return {
    action: {
      type: 'play',
      cards: parse(cards),
      jokers: [],
      factors: terms.map((t) => ({ cards: parse(t), exponent: [] })),
    },
    goal,
  }
}

// Each example is independent. Only the requested effects are graded.
// There is deliberately no "correct list" of enabled rule identifiers.
export const exercises: Exercise[] = [
  {
    id: 'count',
    title: '同じ枚数で返す',
    aim: '場と同じ枚数なら、小さい札でも返せるようにします。',
    hint: '場は1枚です。札の強さを比べず、枚数だけに注目しましょう。',
    hand: '3c4h7s9d',
    field: '5h',
    options: ['sameCount', 'numberOrder', 'numberKind'],
    examples: [test('3c', '受理'), test('4h', '受理'), test('7s', '受理'), test('7s9d', '拒否')],
  },
  {
    id: 'prime',
    title: '大きい素数で返す',
    aim: '小さい数は出せず、合成数の8を宣言すると1枚引くゲームにします。',
    hint: '数の大小、素数かどうか、誤宣言で引く枚数は別々の判定です。',
    hand: '3c7s8d9s',
    field: '5h',
    options: ['numberOrder', 'numberKind', 'penalty', 'cut57'],
    examples: [test('7s', '受理'), test('3c', '拒否'), test('8d', '誤宣言で1枚引く')],
  },
  {
    id: 'cut57',
    title: '57だけは特別',
    aim: '枚数をそろえて素数を出します。57は式なしでも出せて場が流れます。',
    hint: '57と75はどちらも合成数です。57だけを特別扱いするルールを加えます。',
    hand: '5s7s9h3d',
    field: '4s7h',
    options: ['numberKind', 'revolution1729', 'sameCount', 'cut57'],
    examples: [
      test('5s7s', '場流し'),
      test('5s9h', '受理'),
      test('7s5s', '誤宣言'),
      test('3d', '拒否'),
    ],
  },
  {
    id: 'factor',
    title: '式の右辺を活用する',
    aim: '1枚の場に、正しい式を添えて合成数も返せるようにします。',
    hint: '6 = 2 × 3 は左辺が1枚です。式がない6は合成数、23は素数ですが2枚です。',
    hand: '6s2s3d5c',
    field: '5h',
    options: ['sameCount', 'numberKind', 'factors', 'numberOrder'],
    examples: [
      test('6s', '誤宣言'),
      test('6s', '受理', '2s', '3d'),
      test('6s', '誤宣言', '2s', '5c'),
      test('2s3d', '拒否'),
    ],
  },
  {
    id: 'joker',
    title: 'Xを出して続ける',
    aim: 'JにKは返せます。小さい札や2枚の手は出せず、Xならすぐに場が流れます。',
    hint: 'ジョーカーの場流しと、同じ枚数の大きい数で返す条件を組み合わせます。',
    hand: 'XKc2h5h',
    field: 'Jd',
    options: ['jokerCut', 'numberOrder', 'sameCount', 'factors'],
    examples: [test('X', '場流し'), test('Kc', '受理'), test('2h', '拒否'), test('2h5h', '拒否')],
  },
  {
    id: 'revolution',
    title: '1729で革命を起こす',
    aim: '素数を出すゲームに、1729で数の強さが逆転するルールを足します。',
    hint: '場の5より大きな素数で返します。1279は素数で、合成数の1729は特別扱いします。',
    hand: 'As7h2s9d6c',
    field: '5s',
    options: ['numberKind', 'revolution1729', 'numberOrder', 'jokerCut'],
    examples: [
      test('As7h2s9d', '革命'),
      test('As2s7h9d', '受理'),
      test('2s', '拒否'),
      test('6c', '誤宣言'),
    ],
  },
  {
    id: 'pair',
    title: '2枚組で競う',
    aim: '普通の大富豪の出し方です。6の2枚組には、それより強い2枚組を返せます。',
    hint: '同じ数字の組を作ること、枚数が合うこと、場より強いことが条件です。',
    hand: '7s7d8s5s5h3c',
    field: '6s6d',
    options: ['classicGroups', 'stairs', 'classicOrder', 'sameCount'],
    examples: [
      test('7s7d', '受理'),
      test('7s8s', '拒否'),
      test('5s5h', '拒否'),
      test('7s', '拒否'),
    ],
  },
  {
    id: 'stairs',
    title: '階段に8を入れる',
    aim: '普通の大富豪で、スートをそろえた階段を出せるようにします。8を含むと場が流れます。',
    hint: '「同じ数字の組」を土台に階段を許可し、8の特別な効果を加えます。',
    hand: '6s7s8s9h5sJd',
    field: '',
    options: ['classicGroups', 'stairs', 'cut8', 'classicRevolution'],
    examples: [
      test('6s7s8s', '場流し'),
      test('5s6s7s', '受理'),
      test('7s8s9h', '拒否'),
      test('8s', '場流し'),
    ],
  },
  {
    id: 'spade',
    title: 'スペードの3で返す',
    aim: '普通の大富豪のXに、スペードの3だけで返して場を流します。',
    hint: '普通の大富豪の組の強さではXが最強です。3のスートを区別する例外を加えます。',
    hand: '3s3d7hKc',
    field: 'X',
    options: ['classicGroups', 'classicOrder', 'spade3', 'cut8'],
    examples: [test('3s', '場流し'), test('3d', '拒否'), test('7h', '拒否')],
  },
]

export function workshopPosition(task: Exercise, rules: SystemRule[]): Position {
  return {
    settings: {
      ...preset(task.options.includes('classicGroups') ? 'classic' : 'standard'),
      systemRules: rules.slice(),
    },
    hands: [parse(task.hand), ['Kd', 'Qs', '4c']],
    field: task.field
      ? { seat: 1, cards: parse(task.field), jokers: [], stair: false, value: '' }
      : null,
    deck: ['Ac', 'Jc', 'Qc'],
    turn: 0,
    revolution: false,
  }
}

export function assessment(result: Checked, goal: Goal) {
  const m = result.move
  if (!m) return !!result.rejected && goal === '拒否'
  if (m.penalty) return goal === '誤宣言' || (goal === '誤宣言で1枚引く' && m.drawn.length === 1)
  if (m.revolution) return goal === '革命'
  if (m.clear) return goal === '場流し'
  return goal === '受理'
}

export function goalLabel(goal: Goal) {
  if (goal === '受理') return '出せる'
  if (goal === '拒否') return '出せない'
  return goal
}

export type Report = { actual: Checked; matched: boolean }
export type Impact = { id: SystemRule; changed: number[] }

const expectations: Record<Goal, string> = {
  受理: '=受理',
  拒否: 'reject',
  誤宣言: 'penalty',
  誤宣言で1枚引く: '=誤宣言・1枚',
  場流し: 'cut',
  革命: 'flip',
}

export function cases(view: View, lesson: Exercise) {
  return lesson.examples.map(({ action, goal }) => ({
    ...example(view, { seat: 0, action }),
    expect: expectations[goal],
  }))
}

export async function evaluate(lab: PositionLab, lesson: Exercise, ids: SystemRule[]) {
  const { view } = await lab.start(workshopPosition(lesson, ids))
  const reports: Report[] = []
  for (const { action, goal } of lesson.examples) {
    const actual = await lab.probe(0, action)
    if (!actual.move && !actual.rejected)
      throw new Error('この手の判定を読み取れません。もう一度お試しください。')
    reports.push({ actual, matched: assessment(actual, goal) })
  }
  return { reports, view }
}

// Check each subtraction against the original selection. Removing two
// individually optional rules together can have a different effect.
export async function subtract(lab: PositionLab, lesson: Exercise, ids: SystemRule[]) {
  const impact: Impact[] = []
  for (const id of ids) {
    const { reports: without } = await evaluate(
      lab,
      lesson,
      ids.filter((rule) => rule !== id),
    )
    impact.push({ id, changed: without.flatMap((r, i) => (r.matched ? [] : [i + 1])) })
  }
  return impact
}
