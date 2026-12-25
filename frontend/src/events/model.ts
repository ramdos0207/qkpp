import type { Config, EventPreset } from '../play/api'
import type { Identity } from '../app'
import type { Preset } from '../rules/types'

export const modes = { knockout: 'トーナメント', league: 'リーグ', swiss: 'スイス式' }
export const status = { open: '受付中', playing: '進行中', ended: '終了', cancelled: '中止' }
export type TeamSize = 1 | 3 | 5
export type Table = {
  id: string
  table: number
  round: number
  players: string[]
  games: { winner: string; room: string }[]
  room: string
  winner: string
  forfeit: boolean
  role: string
  clubs: string[]
}
export type Fixture = {
  id: string
  round: number
  sides: string[]
  tables: string[]
  wins: number[]
  winner: string
  complete: boolean
}
export type Standing = { user: Identity; wins: number; losses: number; tie: number }
export type TeamStanding = Omit<Standing, 'user'> & {
  club: string
  boardWins: number
  boardLosses: number
}
export type Team = {
  id: string
  name: string
  members: string[]
  ready: boolean
  version: string
}
export type Entrant = { level: number; user: Identity; checked: boolean; eligible: boolean }
export type EventInfo = {
  id: string
  name: string
  host: boolean
  hosts: Identity[]
  target: number
  customName: string | null
  owner: Identity
  start: number
  status: keyof typeof status
  entries: number
  checked: number
  round: number
  rounds: number
  onsite: boolean
  spectatorHands: boolean
  venue: string
  mode: keyof typeof modes
  preset: Preset
  club: string
  joined: boolean
  ready: boolean
  canAdvance: boolean
  teamSize: TeamSize
  teamCount: number
  qualified: number
}

export type EventDetail = EventInfo & {
  version: string
  config: Config
  eventPreset?: EventPreset
  withdrawn: string[]
  chat?: { user: Identity; body: string; at: number }[]
  about: string
  roles: string[]
  entrants: Entrant[]
  teams: Team[]
  tables: Table[]
  fixtures: Fixture[]
  standings: Standing[]
  teamStandings: TeamStanding[]
}
export type Change = (op: string, args?: object, success?: string) => Promise<void>

export function labels(users: Identity[]) {
  const seen = new Set<string>()
  const duplicates = new Set<string>()
  for (const user of users) {
    if (seen.has(user.name)) duplicates.add(user.name)
    seen.add(user.name)
  }
  return new Map(
    users.map((user) => [
      user.id,
      duplicates.has(user.name) && user.handle ? user.name + ' (@' + user.handle + ')' : user.name,
    ]),
  )
}

export function tablePath(eventId: string, t: Table, uid: string) {
  if (t.forfeit || t.players.length === 1) return ''
  if (!t.room)
    return t.winner
      ? ''
      : '#/math/live/' + eventId + '/' + t.id + (t.games.length ? '/' + t.games.length : '')
  return (t.winner ? '#/replay/' : t.players.includes(uid) ? '#/room/' : '#/watch/') + t.room
}
