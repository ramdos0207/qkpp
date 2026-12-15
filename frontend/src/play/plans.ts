import type { Action, MoveRecord } from '../rules/types'
import { numeric, type Declared } from './draft'
import type { Selection } from './sequence'

export type Plan = Selection & { text: string }
export type Submission = { index: number; action: Action; indices: number[] }

export function reservations(plans: Plan[]) {
  const marks = new Map<number, number[]>()
  for (const [position, plan] of plans.entries()) {
    for (const id of plan.tokens.filter(numeric)) {
      marks.set(id, [...(marks.get(id) ?? []), position + 1])
    }
  }
  return marks
}

function signature(action: Action) {
  return JSON.stringify([
    action.type,
    action.cards ?? [],
    action.jokers ?? [],
    (action.factors ?? []).map((f) => [f.cards, f.exponent]),
  ])
}

// Carry plans only across our own confirmed play. A second tab's action,
// a rewind, a penalty, or an unexpected change to the hand invalidates them.
// Matching by rank AND suit uses each occurrence once. Cards received after
// the play are appended, so they must never replace an old reservation.
export function afterPlay(
  plans: Plan[],
  before: string[],
  next: string[],
  row: MoveRecord,
  sent: Submission,
) {
  if (row.penalty || signature(row.action) !== signature(sent.action)) return []
  const spent = new Set(sent.indices)
  const remaining = before.map((_, index) => index).filter((id) => !spent.has(id))
  const size = remaining.length
  if (next.length < size) return []
  const ids = new Map<number, number>()
  for (let i = 0; i < size; i++) {
    const old = remaining.findIndex((id) => before[id] === next[i])
    if (old < 0) return []
    ids.set(remaining.splice(old, 1)[0], i)
  }
  const keep: Plan[] = []
  for (const plan of plans) {
    if (plan.tokens.some((t) => numeric(t) && !ids.has(t))) continue
    const declared: Declared = {}
    const tokens = plan.tokens.map((t) => {
      if (!numeric(t)) return t
      const id = ids.get(t)!
      if (plan.declared[t] !== undefined) declared[id] = plan.declared[t]
      return id
    })
    keep.push({ tokens, declared, text: plan.text })
  }
  return keep
}
