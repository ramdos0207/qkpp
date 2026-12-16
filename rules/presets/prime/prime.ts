export function onPlay(): void {
  if (action.groups("factors").length > 0 || IsSoloJoker()) return
  const n = BigInt.fromString(Digits(action.cards))
  const kinds = params.string("kind").split(",")
  const prime = isPrime(n)
  const ok = prime ? kinds.includes("prime") :
    (kinds.includes("composite") && n > BigInt.fromInt(1)) ||
    (kinds.includes("semiprime") && isSemiprime(n))
  if (!ok) {
    Penalty()
    Pass()
    return accept("foul")
  }
  PutCards()
  return accept()
}
