import {
  presetFeatures,
  cardList,
  hasRule,
  isClassic,
  presetLabel,
  featureDescriptions,
  openHandsLabel,
  type Settings,
} from '../rules/types'
import { allowedKinds, cardsOnly, penaltyText, ruleLabel } from './mode'
const ranks = 'A23456789TJQKX'
const refill = { fifo: '古い順', shuffle: 'シャッフル', none: '補充なし' }

export const includedRules = presetFeatures
export function usesDeck(settings: Settings) {
  return !isClassic(settings)
}
export function closing(settings: Settings) {
  return '全員の順位が決まる'
}

export function exchangeLabel(settings: Settings) {
  if (!hasRule(settings, 'exchange')) return 'なし'
  return '前局の順位に従って交換・普通の大富豪の順'
}

export function openHandsNotice(_settings: Settings) {
  return '対局中は全員の手札が対局者と観戦者に公開されます。'
}
export function deck(cfg: Settings) {
  const cards = cardList(cfg.deck)
  const jokers = cards.filter((rank) => rank === 14).length || cfg.jokers
  const plain = cards.filter((rank) => rank !== 14).length
  return { plain, jokers, perDeck: plain + jokers }
}

export function seating(
  settings: Settings,
  players: number,
  _previous: number[],
  _capacity: number,
) {
  const seats = Math.max(2, players)
  const { perDeck, jokers } = deck(settings)
  const all = isClassic(settings)
  const required = (all ? 1 : settings.handSize) * seats
  const minimum = Math.max(1, Math.ceil(required / perDeck))
  const copies = settings.decks || Math.max(Math.ceil(seats / 4), minimum)
  const total = copies * perDeck
  const warning =
    minimum > copies
      ? seats +
        '人で配るには札が' +
        (required - total) +
        '枚足りません。デッキ数を自動か' +
        minimum +
        '組以上にしてください。'
      : ''
  return {
    seats,
    team: false,
    uncertain: false,
    extra: new Map<number, number>(),
    noX: new Set<number>(),
    warning,
    perDeck,
    jokers,
    copies,
    total,
    remaining: all ? 0 : total - required,
  }
}
export function ruleChanges(before: Settings, after: Settings) {
  const changed: string[] = []
  function compare(label: string, a: string, b: string) {
    if (a !== b) changed.push(label + '　' + a + ' → ' + b)
  }
  compare('ルール', presetLabel(before), presetLabel(after))
  const oldRules = includedRules(before)
  const current = includedRules(after)
  const removed = oldRules.filter((id) => !current.includes(id))
  const added = current.filter((id) => !oldRules.includes(id))
  if (removed.length)
    changed.push('外したルール　' + removed.map((id) => featureDescriptions[id].name).join('・'))
  if (added.length)
    changed.push('加えたルール　' + added.map((id) => featureDescriptions[id].name).join('・'))
  const describe = (cfg: Settings) => ({
    配札: ruleLabel(cfg, 'dealAll', featureDescriptions.dealAll.name, cfg.handSize + '枚'),
    誤宣言: penaltyText(cfg),
    進数: cardsOnly(cfg) ? '使用しない' : cfg.base + '進数',
    出せる数: cardsOnly(cfg) ? '札で判定' : allowedKinds(cfg),
    山札の補充: ruleLabel(cfg, 'refill', refill[cfg.refill], '補充なし'),

    終局: closing(cfg),
  })
  const initial = describe(before)
  const next = describe(after)
  for (const key of Object.keys(next) as (keyof typeof next)[])
    compare(key, initial[key], next[key])
  compare(openHandsLabel, before.openHands ? 'あり' : 'なし', after.openHands ? 'あり' : 'なし')
  compare(
    'デッキ数',
    before.decks ? before.decks + '組' : '自動',
    after.decks ? after.decks + '組' : '自動',
  )
  compare('Xの枚数', deck(before).jokers + '枚', deck(after).jokers + '枚')
  if (before.deck !== after.deck) {
    const old = cardList(before.deck)
    const next = cardList(after.deck)
    const updates = Array.from(ranks.slice(0, -1)).flatMap((rank, i) => {
      const a = old.filter((r) => r === i + 1).length
      const b = next.filter((r) => r === i + 1).length
      return a === b ? [] : [rank + ' ' + a + '→' + b]
    })
    if (updates.length) changed.push('1組の札　' + updates.join('、'))
  }
  return changed
}

export const proposalChanges = ruleChanges
