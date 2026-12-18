export function IsRevolution(): bool {
  return gameState["revolution"] == "1"
}

export function onPlay(): void {
  if (!IsPlainNumber(params.int("revolutionNumber"))) return
  PutCards()
  gameState["revolution"] = IsRevolution() ? "" : "1"
  return accept()
}
