import type { Position } from '../play/api'
import { cardsOnly } from '../play/mode'
import { hasRule, preset, validateDraft, type MoveRecord, type Settings } from '../rules/types'
import { ranks } from './notation'

export type Zone = number | 'field' | 'deck'
export type Placement = {
  hands: string[]
  noCpuTurn: boolean
  deck: string
  field: string
  seat: number
  jokers: string
  turn: number
  revolution: boolean
  own: number
}
export type Content = Placement & {
  settings: Settings
  title: string
  collection: string
  intended: string
  level: number
}
export type PuzzlePosition = Position & { noCpuTurn?: boolean }
export const noCpuTurnLabel = 'CPUに手番を渡したら負け'
export type Recording = { log: MoveRecord[]; cursor: number }
export type Draft = { id: string; data: Content; at: number; recording?: Recording }
export type Slot = { card: string; declaration?: string }

export function defaults(level = 2): Content {
  return {
    hands: ['573', 'K'],
    deck: '',
    field: '',
    seat: 1,
    jokers: '',
    turn: 0,
    revolution: false,
    own: 0,
    level,
    settings: preset(),
    noCpuTurn: false,
    title: '',
    collection: '',
    intended: '',
  }
}

export function fromReplay(value: PuzzlePosition, level: number): Content {
  return {
    ...defaults(level),
    hands: value.hands.map((h, i) => (value.noCpuTurn && i === 1 ? '' : h.join(' '))),
    deck: value.deck.join(' '),
    turn: value.turn,
    own: value.turn,
    revolution: value.revolution,
    settings: value.settings,
    noCpuTurn: value.noCpuTurn ?? false,
    field: value.field?.cards.join(' ') || '',
    jokers: value.field?.jokers.join(',') || '',
    seat: value.field?.seat ?? (value.turn ? 0 : 1),
  }
}

// A compact row may mix suit-qualified and bare ranks. Separators don't
// carry meaning: the first physical card on the left is always the first draw.
export function parse(text: string) {
  const raw = text
    .normalize('NFKC')
    .replace(/[\s,、・·]/g, '')
    .replaceAll('1', 'A')
    .replaceAll('♠', 's')
    .replaceAll('♥', 'h')
    .replaceAll('♦', 'd')
    .replaceAll('♣', 'c')
  const chunks = raw.match(/X|[A2-9TJQK][shdc]?/gi) ?? []
  if (chunks.join('') !== raw) return []
  return chunks.map((c) => c[0].toUpperCase() + (c[1]?.toLowerCase() || ''))
}

export function zoneName(zone: Zone) {
  return zone === 'deck' ? '山札' : zone === 'field' ? '場' : '第' + (zone + 1) + '席'
}
export function zones(value: Placement): Zone[] {
  if (value.noCpuTurn) return [0, 'deck', 'field']
  return [...value.hands.keys(), 'deck', 'field']
}
export function raw(value: Placement, zone: Zone) {
  return typeof zone === 'number' ? value.hands[zone] : value[zone]
}
export function countCards(value: Placement) {
  return zones(value).reduce<number>((n, z) => n + parse(raw(value, z)).length, 0)
}
function row(value: Placement, zone: Zone) {
  const text = raw(value, zone)
  const list = parse(text)
  if (text.trim() && !list.length)
    throw new Error(zoneName(zone) + 'の札を読めません。A・2〜9・T・J・Q・K・Xで指定してください。')
  return list
}
function declarations(text: string) {
  return text.trim()
    ? text
        .normalize('NFKC')
        .trim()
        .split(/[、,\s]+/)
    : []
}
export function slots(value: Placement, zone: Zone): Slot[] {
  const declared = zone === 'field' ? declarations(value.jokers) : []
  return row(value, zone).map((card) =>
    card === 'X' ? { card, declaration: declared.shift() } : { card },
  )
}
// Keep a declaration attached to its physical wildcard when reordering the
// field. Moving a joker from a hand requires a new declaration.
export function replaceZone(value: Placement, zone: Zone, cards: Slot[]): Placement {
  const text = cards.map((s) => s.card).join(' ')
  if (zone === 'field') {
    const jokers =
      cards.length > 1
        ? cards
            .filter((s) => s.card === 'X')
            .map((s) => s.declaration || '?')
            .join(',')
        : ''
    return { ...value, field: text, jokers }
  }
  if (zone === 'deck') return { ...value, deck: text }
  return { ...value, hands: value.hands.map((h, i) => (i === zone ? text : h)) }
}
export function editZone(value: Placement, zone: Zone, text: string): Placement {
  if (zone === 'field') {
    const changed = (value.field.match(/x/gi)?.length ?? 0) !== (text.match(/x/gi)?.length ?? 0)
    return { ...value, field: text, jokers: changed ? '' : value.jokers }
  }
  if (zone === 'deck') return { ...value, deck: text }
  return { ...value, hands: value.hands.map((h, i) => (i === zone ? text : h)) }
}

export type Place = 'first' | 'last' | 'before' | 'after'
export function relocate(
  value: Placement,
  source: Zone,
  picked: number[],
  target: Zone | null,
  place: Place,
) {
  const all = slots(value, source)
  const choosing = new Set(picked)
  const selected = picked.map((i) => all[i])
  if (!picked.length || selected.some((s) => !s) || choosing.size !== picked.length)
    throw new Error('札の並びが変わりました。移す札を選び直してください。')
  const rest = all.filter((_, i) => !choosing.has(i))
  const cleared = replaceZone(value, source, rest)
  if (target === null) return { layout: cleared, picked: [] }
  const dest = target === source ? rest : slots(value, target)
  const at =
    place === 'first'
      ? 0
      : place === 'last'
        ? dest.length
        : place === 'before'
          ? Math.max(0, Math.min(...picked) - 1)
          : Math.min(dest.length, Math.max(...picked) + 2 - picked.length)
  dest.splice(at, 0, ...selected)
  return { layout: replaceZone(cleared, target, dest), picked: selected.map((_, i) => at + i) }
}

function fieldValues(value: Content, cards: string[]) {
  if (cardsOnly(value.settings) || cards.length < 2) return []
  const jokers = declarations(value.jokers).map(Number)
  if (
    jokers.length !== cards.filter((c) => c === 'X').length ||
    jokers.some((n) => !Number.isInteger(n) || n < 0 || n > 13)
  )
    throw new Error('場のジョーカーの値が不正です。左から順に0〜13で指定してください。')
  if (cards[0] === 'X' && jokers[0] === 0)
    throw new Error('場の先頭には0を使えません。最初のXを1〜13にしてください。')
  return jokers
}

export function fieldNumber(value: Content) {
  const cards = parse(value.field)
  const base = value.settings.base
  if (
    !cards.length ||
    cardsOnly(value.settings) ||
    !Number.isInteger(base) ||
    base < 2 ||
    base > 36
  )
    return ''
  if (cards.length === 1 && cards[0] === 'X') return 'X'
  try {
    const xs = fieldValues(value, cards)
    return cards
      .map((c) => (c === 'X' ? xs.shift()! : ranks.indexOf(c[0]) + 1).toString(base))
      .join('')
      .toUpperCase()
  } catch {
    return ''
  }
}

export function position(value: Content): PuzzlePosition {
  const invalid = validateDraft(value.settings)
  if (invalid) throw new Error(invalid)
  if (value.noCpuTurn && (value.hands.length !== 2 || value.turn !== 0))
    throw new Error('手番を渡せない詰めは2人用です。第1席を手番にしてください。')
  const hands = value.hands.map((_, i) => {
    if (value.noCpuTurn && i === 1) return []
    const cards = row(value, i)
    if (!cards.length || cards.length > 128)
      throw new Error(zoneName(i) + 'に1〜128枚の手札を置いてください。')
    return cards
  })
  const cards = row(value, 'field')
  if (clearsOnJoker(value))
    throw new Error('Xの1枚出しはすぐに場が流れます。場を空にし、次の手番を指定してください。')
  const deck = row(value, 'deck')
  if (deck.length > 1024 || cards.length > 128)
    throw new Error('山札は1024枚、場は128枚までにしてください。')
  if (!hands[value.turn] || !hands[value.own])
    throw new Error('手番か自分の席がありません。席を選び直してください。')
  if (cards.length && (value.seat === value.turn || !hands[value.seat]))
    throw new Error('場の持ち主が不正です。手番以外の席を指定してください。')
  return {
    hands,
    noCpuTurn: value.noCpuTurn || undefined,
    deck,
    turn: value.turn,
    revolution: value.revolution,
    settings: value.settings,
    field: cards.length
      ? { cards, seat: value.seat, jokers: fieldValues(value, cards), value: '', stair: false }
      : null,
  }
}

export function clearsOnJoker(value: Content) {
  const cards = parse(value.field)
  return hasRule(value.settings, 'jokerCut') && cards.length === 1 && cards[0] === 'X'
}
