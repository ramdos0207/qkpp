import parts from './system-parts.json'
import type { Param, Settings, SystemRule } from './types'

const trials: Record<SystemRule, string> = {
  dealAll: '5',
  diamondStart: '3d',
  exchange: '2',
  exchangeOrder: '2',
  draw: 'QK',
  refill: 'QK',
  passLock: '5',
  penalty: '46',
  firstWin: '57',
  give: '5',
  discard: '5',
  sameCount: 'QK',
  jokerCut: 'X',
  numberOrder: '47',
  numberKind: '46',
  factors: '6=2*3',
  cut57: '57',
  revolution1729: 'A729',
  classicGroups: '5s5h',
  stairs: '7h8h9h',
  classicOrder: '5',
  spade3: '3s',
  cut8: '8',
  classicRevolution: '5s5h5d5c',
}

export function systemSource(cfg: Settings, id: SystemRule) {
  const params: Param[] = []
  if (id === 'firstWin')
    params.push({
      key: 'partFinishers',
      description: '何人上がったら終局するか',
      kind: 'integer',
      min: 1,
      max: 16,
      default: 1,
    })
  if (id === 'give')
    params.push({
      key: 'partRecipient',
      description: '1枚渡す相手',
      kind: 'choice',
      options: ['次の席', '前の席', '場を出した人', '1人飛ばして次の席'],
      default: 0,
    })
  if (id === 'discard')
    params.push({
      key: 'partDiscardMin',
      description: '捨てられる手札の最小枚数',
      kind: 'integer',
      min: 2,
      max: 128,
      default: 2,
    })
  if (id === 'exchangeOrder')
    params.push({
      key: 'partExchangeOrder',
      description: '交換する札の強さ',
      kind: 'choice',
      options: [
        '数字順（Aが最弱）',
        '大富豪の順（3が最弱）',
        '数字の逆順（Kが最弱）',
        '素数の札を優先',
      ],
      default: 0,
    })
  if (id === 'numberKind')
    params.push({
      key: 'partNumbers',
      description: '式なしで出せる数',
      kind: 'multiple',
      options: ['素数', '半素数', '合成数'],
      default: cfg.allow.reduce((n, a) => n | { prime: 1, semiprime: 2, composite: 4 }[a], 0),
    })
  if (id === 'refill')
    params.push({
      key: 'partRefill',
      description: '山札の補充方法',
      kind: 'choice',
      options: ['補充しない', '古い順', 'シャッフル'],
      default: { none: 0, fifo: 1, shuffle: 2 }[cfg.refill],
    })
  if (id === 'penalty')
    params.push({
      key: 'partPenalty',
      description: '誤宣言で引く枚数（-1で使った枚数）',
      kind: 'integer',
      min: -1,
      max: 54,
      default: cfg.penalty,
    })
  return { source: parts[id], params, test: trials[id] }
}
