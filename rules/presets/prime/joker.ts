export function onPlay(): void {
  if (!IsSoloJoker()) return
  Cut()
  return accept()
}
