import type { Action, MoveRecord } from '../rules/types'
import type { Active, Player } from './api'
import { changesOrder, compose, draft } from './draft'
import { cardsOnly } from './mode'

// Flatten a played action in declaration order. Factor and exponent cards
// count towards the size of a play, but not towards the number on the table.
export function played(action: Action, classic: boolean, base: number) {
  const cards = [
    ...(action.cards ?? []),
    ...(action.factors ?? []).flatMap((f) => [...f.cards, ...f.exponent]),
  ]
  const selection = compose(cards, action)
  const { text } = draft(selection.tokens, cards, selection.declared, base, classic)
  return { cards, tokens: selection.tokens, text }
}

export function displayName(player: Player, seat: number, anonymous: boolean) {
  if (!anonymous) return player.name
  return (player.level ? 'bot ' : '対局者') + (seat + 1)
}

export interface Highlight {
  label: string
  index: number
  move: MoveRecord
  count: number
}

function countUsed(action: Action) {
  return (
    (action.cards?.length ?? 0) +
    (action.factors ?? []).reduce((n, f) => n + f.cards.length + f.exponent.length, 0)
  )
}

/** Only show a successful move from this game. Negative positions explicitly
 * ask for the ranking alone. Never include moves before a practice restart. */
export function imageMove(room: Active, index: number, anonymous: boolean): Highlight | null {
  const move = room.view.log[index]
  if (!move || index < (room.practiceFrom || 0) || move.penalty || move.action.type !== 'play')
    return null
  const count = countUsed(move.action)
  const label =
    cardsOnly(room.config.settings) || !move.value || move.value === 'X'
      ? count + '枚出し'
      : displayName(room.players[move.seat], move.seat, anonymous)
  return { move, index, label, count }
}

export function highlights(room: Active): Highlight[] {
  const { log, rank } = room.view
  let finish: Highlight | undefined
  let largest: Highlight | undefined
  let mistake: Highlight | undefined
  let effect: Highlight | undefined
  for (let index = room.practiceFrom || 0; index < log.length; index++) {
    const move = log[index]
    const { action } = move
    if (action.type !== 'play') continue
    const count = countUsed(action)
    const entry = { index, move, count }
    if (move.penalty) {
      if (!mistake && move.seat === room.me) mistake = { ...entry, label: '自分の誤宣言' }
      continue
    }
    if (move.out && move.seat === rank[0]) finish = { ...entry, label: '勝者の上がり' }
    if (!largest || count > largest.count) largest = { ...entry, label: '最多枚数の手' }
    if (changesOrder(log, index, room.practice)) {
      effect = { ...entry, label: move.revolution ? '革命' : '革命返し' }
    } else if (move.clear && !effect) effect = { ...entry, label: '場流し' }
  }
  const found: Highlight[] = []
  for (const entry of [finish, largest, mistake, effect]) {
    if (entry && !found.some((h) => h.index === entry.index)) found.push(entry)
  }
  return found.slice(0, 3)
}
