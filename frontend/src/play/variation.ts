import type { Action, Review } from '../rules/types'

export const variationLimit = 32

export type Line = {
  actions: Action[]
  pos: Review
  rates: number[][]
}

// Keep branch snapshots independent. Trying a different move after rewinding
// replaces the continuation, but named comparisons still point at the old line.
export function continuation(start: number, pos: Review, rates: number[][]): Line {
  const actions = pos.view.log.slice(start).map((m) => m.action)
  if (actions.length > variationLimit || rates.length !== actions.length + 1) {
    throw new Error('検討手順を再現できません。局面を開き直してください。')
  }
  return { actions, pos, rates }
}

export function shift(from: number, to: number) {
  const delta = Math.round((to - from) * 10) / 10
  return (delta > 0 ? '+' : '') + delta.toFixed(1)
}
