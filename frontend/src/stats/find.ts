import type { Sheet } from './model'
import { normalize } from '../numbers/notation'

export const moveLabels: Record<string, string> = {
  play: '札を出す',
  prime: '素数',
  factors: '合成数出し',
  cut57: '57で場を流す',
  revolution: '革命',
  joker: 'ジョーカー使用',
  afterDraw: '引いてから出す',
  long: '5枚以上の出し方',
  faces: 'T・J・Q・Kだけで2枚以上',
  out: '上がり',
  miss: '誤宣言',
  pass: 'パス',
  timeout: '時間切れ',
  clear: '場を流す',
  draw: 'ドロー',
  transfer: '渡す・捨てる',
}

export const initialSearch = () => ({
  term: '',
  kind: '',
  by: '',
  cards: 0,
  minCards: 0,
  numericOnly: false,
})
export type MoveSearch = ReturnType<typeof initialSearch>

export const initialFilters = () => ({
  q: '',
  preset: '',
  ranked: false,
  onlyHall: false,
  mine: false,
  players: 0,
  against: '',
  outcome: '',
  start: '',
  end: '',
  sort: '',
  custom: '',
})
export type Filters = ReturnType<typeof initialFilters>
const date = (day: number) => new Date(day * 86400000).toISOString().slice(0, 10)
export const dayOf = (ms: number) => date(Math.floor((ms + 9 * 3600000) / 86400000))

export function matching(game: Sheet, filters: Filters, archive: boolean) {
  const f = filters
  const q = f.q.trim().replace(/^@/, '').toLocaleLowerCase()
  return (
    (!f.preset || game.preset === f.preset) &&
    (!f.ranked || game.ranked) &&
    (!f.players || game.players.length === f.players) &&
    (!f.custom || (f.custom === 'custom' ? !game.official : game.official)) &&
    (!f.start || dayOf(game.at) >= f.start) &&
    (!f.end || dayOf(game.at) <= f.end) &&
    (!f.against || (f.against === 'bot' ? game.bot : !game.bot)) &&
    (archive
      ? (!f.onlyHall || game.hall) && (!f.mine || game.stars)
      : !f.outcome ||
        (f.outcome === 'won'
          ? game.won
          : f.outcome === 'lost'
            ? !game.won && !game.left
            : game.left)) &&
    (!q ||
      game.players.some(
        (p) => p.name.toLocaleLowerCase().includes(q) || p.handle.toLowerCase().includes(q),
      ))
  )
}

export function order(games: Sheet[], key: string, archive: boolean) {
  if (key === 'old') return games.slice().reverse()
  if (key === 'moves') return games.slice().sort((a, b) => b.moves - a.moves)
  if (key === 'search')
    return games.slice().sort((a, b) => (b.search?.total ?? 0) - (a.search?.total ?? 0))
  return key === 'votes' || (!key && archive)
    ? games.slice().sort((a, b) => +b.hall - +a.hall || b.votes - a.votes)
    : games
}

export function searchParams(input: MoveSearch) {
  const term = normalize(input.term.replace(/[⁰¹²³⁴⁵⁶⁷⁸⁹]+/g, '^$&'))
  return { ...input, term, cards: input.cards || 0, minCards: input.minCards || 0 }
}

export function strategyLink(
  n: string,
  strategy: boolean,
  preset: string,
  people: number,
  matchType: string,
  days: number,
) {
  const query = new URLSearchParams({
    [strategy ? 'kind' : 'cards']: n,
    preset,
    people: String(people),
    matchType,
    days: String(days),
  })
  return '#/history/find/' + encodeURIComponent(query.toString())
}

export function strategyFilter(path: string, day: number) {
  const p = new URLSearchParams(path)
  const f = initialFilters()
  const s = initialSearch()
  const kind = p.get('kind') || ''
  if (Object.hasOwn(moveLabels, kind)) s.kind = kind
  if (kind === 'revolution') s.term = '1729'
  s.by = 'self'
  s.cards = Number(p.get('cards')) || 0
  s.numericOnly = true
  f.preset = p.get('preset') || ''
  f.players = Number(p.get('people')) || 0
  const match = p.get('matchType')
  f.ranked = match === 'rated'
  if (match === 'bot' || match === 'human') f.against = match
  const days = Number(p.get('days'))
  if ([7, 30, 365].includes(days)) f.start = date(day + 1 - days)
  return { filters: f, search: s, casual: match === 'casual' }
}
