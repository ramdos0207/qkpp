export function IsRevolution(): bool {
  return gameState["revolution"] == "1"
}

export function onPlay(): void {
  if (!IsPlainNumber(1729)) return
  PutCards()
  gameState["revolution"] = IsRevolution() ? "" : "1"
  return accept()
}
