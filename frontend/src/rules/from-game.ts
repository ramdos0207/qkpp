import type { Action, MoveRecord, View } from './types'
import { scenario, type Prior, type Scenario } from './samples'

// The editor needs the visible parts of the table, never the unrevealed
// cards, room ID, invitation, account names or the order of the deck.
function literal(action: Action) {
  if (action.type !== 'play' || !action.cards) return ''
  const factors = action.factors
    ?.map((f) => f.cards.join('') + (f.exponent.length ? '^' + f.exponent.join('') : ''))
    .join('*')
  return (
    action.cards.join('') +
    (factors ? '=' + factors : '') +
    (action.jokers?.map((v) => '|X=' + v).join('') || '')
  )
}
export function recentPlays(log: MoveRecord[], end: number) {
  const history: Prior[] = []
  let cleared = false
  for (let i = end - 1; i >= 0 && history.length < 8; i--) {
    const record = log[i]
    cleared ||= record.clear
    if (record.penalty || record.action.type !== 'play' || !record.action.cards) continue
    history.unshift({
      text: record.action.cards.join(''),
      seat: record.seat,
      clear: cleared,
      revolution: record.revolution,
    })
    cleared = false
  }
  return history
}
export function fromGame(
  view: View,
  log: MoveRecord[],
  index: number,
  candidates: Action[],
): Scenario[] {
  const value = view.field
  const field = value ? literal({ type: 'play', cards: value.cards, jokers: value.jokers }) : ''
  if (
    view.finished ||
    field.length > 128 ||
    view.remaining > 1024 ||
    view.hands.length > 16 ||
    view.hands[view.turn].length > 128
  )
    return []
  const history = recentPlays(log, index)
  if (history.some((h) => h.text.includes('?'))) return []
  const plays = [log[index]?.action, ...candidates].filter(Boolean).map(literal)
  return [...new Set(plays)]
    .filter((p) => p && !p.includes('?') && p.length <= 128)
    .slice(0, 12)
    .map((play) => ({
      ...scenario(play, field),
      turn: view.turn,
      fieldSeat: value?.seat,
      history: structuredClone(history),
      remaining: view.remaining,
      revolution: view.revolution,
      drew: view.drew,
      hand: view.hands[view.turn].length,
    }))
}
