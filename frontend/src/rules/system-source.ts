import parts from './system-parts.json'
import type { Param, Settings, SystemRule } from './types'

const trials: Record<SystemRule, string> = {
  dealAll: '5',
  diamondStart: '3d',
  exchange: '2',
  draw: 'QK',
  refill: 'QK',
  passLock: '5',
  penalty: '46',
  firstWin: '57',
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
