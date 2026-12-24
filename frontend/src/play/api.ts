import { botLabel, botRequest, profiles } from './bots'
import { get } from 'svelte/store'
import { call, go, me, identityVersion } from '../app'
import { features } from '../features'
import {
  modified,
  presetLabel,
  type Action,
  type Field,
  type Settings,
  type View,
} from '../rules/types'

export const levels = ['', '入門', '初級', '中級', '上級', '達人']

export function botLevels(settings?: Settings) {
  const names = levels.slice(1)
  if (settings && modified(settings)) return names
  return names.map((name, i) => botLabel(name, i + 1, settings?.preset ?? 'standard'))
}

export const accessLabels = { public: '公開', private: '招待制', club: 'クラブ限定' }
export const accessOptions = Object.entries(accessLabels).filter(
  ([key]) => features.clubs || key !== 'club',
)
export function roomEnabled(room: Summary | Room) {
  // Finished games remain accessible from match history.
  if (room.phase === 'finished') return true
  const access = 'config' in room ? room.config.access : room.access
  return (features.events || !room.tournament) && (features.clubs || access !== 'club')
}
export function templateEnabled(template: Template) {
  return features.clubs || template.config.access !== 'club'
}
export const modeLabels = {
  perTurn: '手番ごと',
  fischer: 'フィッシャー',
  none: '時間無制限',
  correspondence: '通信対局',
}
export interface Clock {
  mode: keyof typeof modeLabels
  seconds: number
  increment: number
}
export interface Config {
  title: string
  capacity: number
  access: keyof typeof accessLabels
  club: string
  first: number | null
  ranked: boolean
  spectatorHands: boolean
  settings: Settings
  clock: Clock
}
export interface Template {
  eventBundle?: { preset: EventPreset }
  id: string
  name: string
  config: Config
  bots: number[]
  publications?: ({ id: string; name: string; author: string; version: number } | null)[]
}

export function templateBot(t: Template, i: number) {
  const bot = t.publications?.[i]
  return bot ? bot.name + '（' + bot.author + '）v' + bot.version : levels[t.bots[i]] + 'bot'
}

export function matchesTemplate(t: Template, search: string) {
  return [
    t.name,
    t.config.title,
    t.eventBundle?.preset.name ?? presetLabel(t.config.settings),
    clockLabel(t.config.clock),
    accessLabels[t.config.access],
    ...t.bots.map((_, i) => templateBot(t, i)),
  ]
    .join(' ')
    .toLowerCase()
    .includes(search.trim().toLowerCase())
}

const limits = {
  full: '満席',
  tournament: '大会出場者のみ',
  rated: '登録者のみ',
  friends: 'ホストのフレンドのみ',
}
type Restriction = keyof typeof limits
export interface Summary extends Omit<Config, 'settings' | 'first'> {
  id: string
  host: string
  isHost?: boolean
  seats: number
  label: string
  official: boolean
  openHands: boolean
  paused: boolean
  restriction?: Restriction | null
  phase: 'waiting' | 'playing'
  joined: boolean
  invited: boolean
  myTurn: boolean
  tournament: boolean
  round: number
  created: number
  bots: number
}
export interface Lobby {
  online: number
  rooms: Summary[]
}
export interface Player {
  botKind?: 'auto' | 'custom' | 'official' | 'published'
  botId?: string
  botVersion?: number
  botRating?: number
  uid: string
  name: string
  handle: string
  icon: string
  iconUrl?: string
  guest: boolean
  level: number
  ready: boolean
  wins: number
}
export interface Message {
  uid: string
  name: string
  body: string
  at: number
}
export interface Timer {
  since: number
  deadline: number | null
  bank: number[]
  misses: number[]
}
export interface Outcome {
  delta: number
  achievements?: string[]
  hnp?: string[]
  discoveries?: string[]
}
export type EventPreset = { name: string; actions: { id: string; label?: string }[] }
export interface Room {
  botTarget?: string | null
  eventPreset?: EventPreset
  eventView?: import('../rules/events/types').EventView
  id: string
  host: string
  key?: string
  now: number
  chat?: Message[]
  me: number | null // index of this user, null in spectator mode
  players: Player[]
  config: Config
  phase: 'waiting' | 'playing' | 'finished'
  setupRevision: number
  restriction?: Restriction | null
  official: boolean
  /** A user preset. Standard presets, even with modified details, are false. */
  custom: boolean
  label: string
  tournament: boolean
  practice: boolean
  practiceFrom: number
  previous: number[]
  previousId?: string
  round: number
  rematch: string | null
  paused: boolean
  timer?: Timer
  view: View | null
  score?: string
  result?: Record<string, Outcome>
}
export type Active = Room & { view: View }
export function previousResult(room: Room) {
  return room.previousId ? '#' + (room.me === null ? '/watch/' : '/room/') + room.previousId : ''
}
export interface Position {
  settings: Settings
  hands: string[][]
  deck: string[]
  field: Field | null
  turn: number
  revolution: boolean
}

export type Send = (op: string, data?: object) => Promise<boolean>

export function duration(seconds: number) {
  if (seconds % 86400 === 0) return seconds / 86400 + '日'
  if (seconds % 3600 === 0) return seconds / 3600 + '時間'
  if (seconds % 60 === 0) return seconds / 60 + '分'
  return seconds + '秒'
}
export function clockLabel(clock: Clock, ratedSolo = false): string {
  switch (clock.mode) {
    case 'none':
      return ratedSolo ? '1手24時間で投了' : '時間無制限'
    case 'perTurn':
      return '1手' + duration(clock.seconds)
    case 'correspondence':
      return '通信・1手' + duration(clock.seconds)
    case 'fischer':
      return duration(clock.seconds) + '＋' + duration(clock.increment)
  }
}
export function ratedBotNotice(clock: Clock) {
  return clock.mode === 'none'
    ? '自分の手番を24時間以内に終えないと、自動で投了します。'
    : '自分の手番で2回続けて時間切れになると、自動で投了します。'
}

export function ratedBotGame(room: Room | Summary) {
  if ('bots' in room) return room.ranked && room.bots > 0 && room.seats === room.bots + 1
  return (
    room.config.ranked &&
    room.players.length > 1 &&
    room.players.filter((p) => !p.level).length === 1
  )
}

export function roomName(room: Pick<Summary, 'title' | 'host'>) {
  return room.title || room.host + 'の部屋'
}

interface RoomEntry {
  action: 'join' | 'watch' | 'resume'
  label: string
  reason: string
}
export function roomEntry(room: Summary): RoomEntry {
  if (room.joined) return { action: 'resume', label: '戻る', reason: '' }
  if (room.phase === 'playing') return { action: 'watch', label: '観戦', reason: '' }
  const restriction =
    room.restriction ??
    (room.tournament ? 'tournament' : room.seats >= (room.capacity || 16) ? 'full' : null)
  if (restriction) return { action: 'watch', label: '観戦', reason: limits[restriction] }
  return { action: 'join', label: '参加', reason: '' }
}
export async function enterRoom(room: Summary): Promise<void> {
  const { action } = roomEntry(room)
  if (action === 'join') return join(room.id)
  go((action === 'watch' ? '/watch/' : '/room/') + room.id)
}

async function open(op: string, data: object) {
  const { id } = await call<{ id: string }>('play.' + op, data)
  go('/room/' + id)
}
export async function quickBot(level: number) {
  await open('solo', botRequest(profiles[level - 1].id))
}
export async function solo(settings: Settings, bot: string, seats: number) {
  await open('solo', { settings, ...botRequest(bot), seats })
}
export async function practiceBot(position: Position, level = 3, seat = 0) {
  await open('practice', { position, level, seat })
}
export async function branch(
  id: string,
  key: string,
  index: number,
  level: number,
  seat: number,
  line?: Action[],
) {
  await open('branch', { id, key, index, level, seat, line })
}
export async function create(data: object = {}) {
  await open('create', data)
}
export async function join(id: string, key = '') {
  await open('join', { id, key })
}
// A fresh template or rematch may have been opened or edited by another
// client while this request was in flight. Only start the reviewed, bot-only
// configuration. All other outcomes fall back to the normal waiting room.
async function enterPrepared(
  op: 'play.create' | 'play.rematch',
  data: object,
  match?: (next: Room) => boolean,
) {
  const route = location.hash
  const account = get(me).id
  const context = get(identityVersion)
  const current = () =>
    location.hash === route && get(me).id === account && get(identityVersion) === context
  const { id } = await call<{ id: string }>(op, data)
  try {
    if (!current() || !match) return
    const next = await call<Room>('play.room', { id })
    if (
      current() &&
      next.phase === 'waiting' &&
      next.host === account &&
      next.me !== null &&
      !next.config.ranked &&
      !next.practice &&
      !next.tournament &&
      Number.isSafeInteger(next.setupRevision) &&
      next.players.length > 1 &&
      next.players.every((p, i) => p.ready && (i === next.me || p.level > 0)) &&
      match(next)
    ) {
      await call('play.start', { id, setupRevision: next.setupRevision })
    }
  } finally {
    if (current()) go('/room/' + id)
  }
}

export async function rematch(source: Room, quick: boolean) {
  const same = (next: Room) =>
    next.me === source.me &&
    next.round === source.round + 1 &&
    next.players.length === source.players.length &&
    next.players.every(
      (p, i) =>
        p.uid === source.players[i].uid &&
        p.level === source.players[i].level &&
        p.botId === source.players[i].botId,
    ) &&
    JSON.stringify(source.config) === JSON.stringify(next.config)
  await enterPrepared(
    'play.rematch',
    { id: source.id },
    quick && !source.rematch && !source.config.ranked ? same : undefined,
  )
}

export async function startTemplate(item: Template) {
  const same = (next: Room) =>
    next.me === 0 &&
    next.round === 1 &&
    next.players.length === item.bots.length + 1 &&
    item.bots.every((level, i) => {
      const p = next.players[i + 1]
      return (
        p.level === level &&
        (p.botKind === 'published' ? p.botId : undefined) === item.publications?.[i]?.id
      )
    }) &&
    JSON.stringify(item.config) === JSON.stringify(next.config)
  await enterPrepared('play.create', { template: item.id }, same)
}
