import { parse, stringify } from 'smol-toml'
import { cardList, isClassic, modified, type Settings } from '../types'
import type { Project } from './types'

// Expand the quick options when opening a copy for source editing.
export function configure(project: Project, s: Settings): Project {
  if (!modified(s)) return project
  const p = parse(project.toml) as Record<string, any>
  const cards = cardList(s.deck)
  const counts: Record<string, number> = {}
  for (const [i, rank] of Array.from('A23456789TJQK').entries()) {
    const n = cards.filter((v) => v === i + 1).length
    for (const [j, suit] of Array.from('shdc').entries()) {
      const copies = Math.ceil((n - j) / 4)
      if (copies !== 1) counts[rank + suit] = copies
    }
  }
  p.deck = {
    copies: s.decks || { playersPerCopy: 4, minCardsPerPlayer: isClassic(s) ? 1 : s.handSize },
    jokers: cards.filter((v) => v === 14).length || s.jokers,
    cards: counts,
  }
  p.params = {
    ...p.params,
    handSize: s.handSize,
    base: s.base,
    penalty: s.penalty,
    kind: s.allow.join(','),
    openHands: s.openHands,
    refill: s.refill,
  }
  if (!isClassic(s)) {
    p.events.onPlay = p.events.onPlay.filter(
      (id: string) =>
        (id !== 'cut' || s.cut57) &&
        (id !== 'revolution' || s.revolution1729) &&
        (id !== 'factors' || s.factors),
    )
    if (!s.factors) p.actions[0].inputs.length = 1
  }
  return { ...project, toml: stringify(p) }
}
