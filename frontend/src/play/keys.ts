/** Rank keys are independent of deck order, suit and the rule preset. */
export function rankKey(key: string) {
  if (!/^[0-9atjqkx]$/.test(key)) return
  return key === '1' ? 'A' : key === '0' ? 'T' : key.toUpperCase()
}
