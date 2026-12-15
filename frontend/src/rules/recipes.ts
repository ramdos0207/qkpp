import { term, type Program, type Branch, type Term, type Topic } from './conditions'
import { systemRules, type SystemRule } from './types'

const no = (topic: Topic): Term => ({ ...term(topic), op: 'ne' })
const eq = (topic: Topic, value: number): Term => ({ ...term(topic), value })
const atLeast = (topic: Topic, value: number): Term => ({ ...term(topic), value, op: 'gte' })
const row = (terms: Term[], verdict = 0, effects = 0): Branch => ({
  any: false,
  terms,
  then: { verdict, effects },
})
const entry = (name: string, sample: string, field: string, branches: Branch[], verdict = 0) => ({
  name,
  sample,
  field,
  program: { branches, otherwise: { verdict, effects: 0 }, setup: 0, penalty: -1 } as Program,
})

// Editable examples, not alternate definitions of the bundled rules. They
// deliberately illustrate how to change one conventional part of a game.
const recipes = {
  sameCount: entry('場と同じ枚数か、それ以上', 'QK', '5', [row([term('fieldFewer')], 128)]),
  jokerCut: entry('Xの単独出しで逆回り', 'X', '5', [row([term('singleX')], 1, 1024)]),
  numberOrder: entry(
    '小さい数で返す',
    '47',
    '53',
    [
      row([term('free')]),
      row([term('onX')], 128),
      row([term('singleX')]),
      row([term('smaller'), no('revolution')]),
      row([term('larger'), term('revolution')]),
    ],
    128,
  ),
  numberKind: entry(
    '双子素数以外は誤宣言',
    '47',
    '',
    [row([term('singleX')]), row([term('formula')]), row([term('twin')], 1)],
    2,
  ),
  factors: entry(
    '一の位が違う式を拒否',
    'T=2*3',
    '',
    [row([no('formula')]), row([term('unitsMismatch')], 128), row([term('valid')], 1)],
    2,
  ),
  cut57: entry('好きな数で場流し', '59', '', [
    row([{ ...eq('number', 59), key: 'cutNumber' }, no('formula')], 1, 256),
  ]),
  revolution1729: entry('好きな数で革命', 'A729', '', [
    row([{ ...eq('number', 1729), key: 'revolutionNumber' }, no('formula')], 1, 512),
  ]),
  classicOrder: entry(
    '普通の大富豪で弱い組を返す',
    '4s',
    '5s',
    [
      row([term('free')]),
      row([term('singleX')]),
      row([term('groupWeaker'), no('revolution')]),
      row([term('groupStronger'), term('revolution')]),
    ],
    128,
  ),
  spade3: entry('ハートの3でXを返す', '3h', 'X', [
    row([term('onX'), eq('played', 1), eq('suit', 2), eq('first', 4)], 1, 256),
  ]),
  cut8: entry('7を含む組で場流し', '7s', '', [
    row([{ ...eq('contains', 64), key: 'cutRanks' }], 1, 256),
  ]),
  classicRevolution: entry('3枚組か4枚階段で革命', '5s5d5c', '', [
    row([no('isStair'), atLeast('played', 3)], 0, 512),
    row([term('isStair'), atLeast('played', 4)], 0, 512),
  ]),
}

export function conditionExample(id: SystemRule) {
  if (!Object.hasOwn(recipes, id)) return undefined
  const item = structuredClone(recipes[id as keyof typeof recipes])
  item.program.replaces = id
  return item
}

export const replacementExample = (id: SystemRule) =>
  '「' +
  systemRules[id].name +
  '」を置き換えます。条件に合わないときは「どれにも一致しないとき」の判定を使います。'
