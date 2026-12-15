import { slots, zoneName, zones, type Placement, type Zone } from './position'

// Work from a real deal so policy-controlled deck counts and custom card lists
// stay identical to the play screen. Match suited cards first. A bare rank
// must never consume the only copy of a later, explicitly suited card.
export function remainingDeck(value: Placement, pack: string[]) {
  const left = pack.slice()
  const known = zones(value).flatMap((zone) =>
    slots(value, zone).map(({ card }) => ({ card, zone })),
  )
  function take({ zone, card }: { zone: Zone; card: string }) {
    const index = left.findIndex((c) => (card.length === 2 ? c === card : c[0] === card))
    if (index < 0)
      throw new Error(
        zoneName(zone) +
          'の「' +
          card +
          '」がデッキの枚数を超えています。配置かルールを確認してください。',
      )
    left.splice(index, 1)
  }
  known.filter(({ card }) => card.length === 2).forEach(take)
  known.filter(({ card }) => card.length === 1).forEach(take)
  return left
}
