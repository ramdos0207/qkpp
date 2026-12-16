export function onPlay(): void {
  if (action.groups("factors").length > 0 || IsSoloJoker()) return
  if (!isPrime(BigInt.fromString(Digits(action.cards)))) {
    Penalty()
    Pass()
    return accept("foul")
  }
  PutCards()
  return accept()
}
