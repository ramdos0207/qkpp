import type { MoveRecord } from '../rules/types'

export const origins = {
  引: 'この手番に引いた札',
  受: 'ほかの人から受け取った札',
  追: '追加ドローで引いた札',
  罰: '誤宣言で引いた札',
}
type Origin = keyof typeof origins
export type Arrivals = ReadonlyMap<number, Origin>

// The engine appends received cards in their original order. This is only
// for the owner's hand. Use counts, not card identities, so identical cards
// in different decks are still distinct. Never infer an old missing target.
export function arrivals(log: MoveRecord[], start: number, seat: number, handSize: number) {
  const result = new Map<number, Origin>()
  let end = handSize
  function added(count: number, label: Origin) {
    for (let n = 0; n < count && end > 0; n++) result.set(--end, label)
  }
  for (let i = log.length - 1; i >= start && end > 0; i--) {
    const m = log[i]
    if (m.seat === seat) {
      if (m.penalty) added(m.drawn.length, '罰')
      if (m.action.type !== 'draw') break
      added(m.drawn.length, '引')
    } else if (m.action.type === 'give') {
      if (m.giveTo == null) break
      if (m.giveTo === seat) added(1, '受')
    } else if (m.drawTo === seat) {
      added(m.drawCount ?? 0, '追')
    }
  }
  return result
}
