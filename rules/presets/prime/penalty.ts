export function Penalty(): void {
  const n = params.int("penalty")
  Draw(n < 0 ? action.allCards.length : n)
}
