export function CanTake(): bool {
  return deck.length > 0 && turnState["drawn"] == ""
}

export function TakeOne(): void {
  deck[0].move(currentPlayer)
  turnState["drawn"] = "1"
}
