import { cardList, hasRule, type Settings, type Review } from './types'
import { declaration, fieldOf, parseCards, sample, type Scenario } from './samples'

export interface Layout {
  hands: string[]
  turn: number
  deck: string
  field: string
  fieldSeat: number
  drew: boolean
  revolution: boolean
  proposal: string
}

function pack(settings: Settings, seed: number) {
  const labels = '0A23456789TJQKX'
  const ranks = cardList(settings.deck)
  if (!ranks.includes(14)) ranks.push(...Array(settings.jokers).fill(14))
  const suits = Array(15).fill(0)
  const cards = ranks.map((rank) => (rank === 14 ? 'X' : labels[rank] + 'shdc'[suits[rank]++ % 4]))
  // Reproducible filler for artificial scenarios. Real games shuffle in Rust.
  let state = seed >>> 0
  for (let i = cards.length - 1; i > 0; i--) {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0
    const j = state % (i + 1)
    ;[cards[i], cards[j]] = [cards[j], cards[i]]
  }
  return cards
}

// Honor the exact cards to be tested even when a synthetic layout needs
// extra copies. Remaining cards repeat the chosen pack only when exhausted.
export function prepareLayout(
  settings: Settings,
  players: number,
  seed: number,
  entry?: Scenario,
): Layout {
  const test = entry ? sample(entry, settings) : undefined
  const fixed = entry ? declaration(entry.play, settings).hand : []
  const base = pack(settings, seed)
  if (!base.length) throw new Error('札のリストに1枚以上を指定してください。')
  const whole = Array.from(
    { length: Math.max(1, settings.decks || Math.ceil(players / 4)) },
    () => base,
  ).flat()
  for (const card of [...fixed, ...(test?.field?.cards ?? [])]) {
    const ix = whole.indexOf(card)
    if (ix !== -1) whole.splice(ix, 1)
  }
  const take = (count: number) => {
    while (whole.length < count) whole.push(...base)
    return whole.splice(0, count)
  }
  const hands = Array.from({ length: players }, (_, i) =>
    i === (test?.turn ?? 0) && test
      ? [...fixed, ...take(test.hand - fixed.length)].join('')
      : take(settings.handSize).join(''),
  )
  return {
    hands,
    turn: test?.turn ?? 0,
    fieldSeat: test?.field?.seat ?? (test?.turn ? 0 : 1),
    field: entry?.field ?? '',
    deck: take(
      test?.remaining ?? (hasRule(settings, 'dealAll') ? 0 : Math.min(1024, whole.length)),
    ).join(''),
    drew: test?.drew ?? false,
    revolution: test?.revolution ?? false,
    proposal: entry?.play ?? '',
  }
}

export function currentLayout(review: Review): Layout {
  const { view, deck } = review
  const field = view.field
  return {
    hands: view.hands.map((row) => row.join('')),
    turn: view.turn,
    fieldSeat: field?.seat ?? (view.turn + 1) % view.hands.length,
    field: field ? field.cards.join('') + field.jokers.map((v) => '|X=' + v).join('') : '',
    deck: deck.join(''),
    drew: view.drew,
    revolution: view.revolution,
    proposal: '',
  }
}

export function openPosition(layout: Layout, settings: Settings, players: number, seed: number) {
  const turn = layout.turn
  if (turn >= players) throw new Error('手番の席を選び直してください。')
  if (layout.field && (layout.fieldSeat === turn || layout.fieldSeat >= players))
    throw new Error('場の札を出した席は、手番以外の席を選んでください。')
  const field = fieldOf(layout.field, settings, layout.fieldSeat)
  const hands = Array.from({ length: players }, (_, i) => {
    const row = parseCards(layout.hands[i] ?? '')
    if (!row.length || row.length > 128)
      throw new Error('席' + (i + 1) + 'の手札を1〜128枚で入力してください。')
    return row
  })
  const deck = parseCards(layout.deck)
  if (layout.proposal.trim()) {
    const left = hands[turn].slice()
    for (const card of declaration(layout.proposal, settings).hand) {
      const index = left.indexOf(card)
      if (index < 0)
        throw new Error(
          '試す札「' +
            card +
            '」が手番の人の手札にありません。試す札を空欄にするか、手札を直してください。',
        )
      left.splice(index, 1)
    }
  }
  if (layout.drew) {
    if (hands[turn].length < 2 || !hasRule(settings, 'draw'))
      throw new Error('ドロー済みにするには手札が2枚以上で、ドローできるルールが必要です。')
    deck.unshift(hands[turn].pop()!)
  }
  if (deck.length > 1024)
    throw new Error('山札とドローした札の合計が1024枚以内になるようにしてください。')
  return { settings, hands, deck, field, turn, revolution: layout.revolution, seed }
}
