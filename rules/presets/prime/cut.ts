export function onPlay(): void {
  if (!IsPlainNumber(params.int("cutNumber"))) return
  Cut()
  return accept()
}
