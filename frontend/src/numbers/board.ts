import { get } from 'svelte/store'
import { cached, me, remember } from '../app'
import { normalize, ranks } from './notation'
import { ownerOf } from './sheet-shelf'

export type Reading = {
  number: string
  verdict: string
  detail: string
  prime: boolean
  mistake: boolean
}
export type PublicScore = { count: number; value: string; revolution: boolean; places: number[] }
export type Audience = 'players' | 'spectators' | 'analysis'
export type Analysis = { rates: number[]; moves: string[] }
export type Frame = {
  audience?: Audience
  recent?: string[]
  analysis?: Analysis
  status?: string
  values: number[]
  seat: number
  running: boolean
  reading: Reading
  score?: PublicScore
}
export type Seat = { name: string; handle: string; hand?: string }
export type Setup = {
  players: Seat[]
  minutes: number
  increment: number
  mode: 'turn' | 'total'
  signal?: number
}
export type Sheet = {
  title: string
  text: string
  members: Record<string, string>
  offline: boolean
}
export const blank: Reading = {
  number: '',
  verdict: '判定待ち',
  detail: '',
  prime: false,
  mistake: false,
}
export const initials: Seat[] = [
  { name: '先手', handle: '' },
  { name: '後手', handle: '' },
]

export function clock(ms: number) {
  const seconds = Math.ceil(Math.max(0, ms) / 1000)
  return Math.floor(seconds / 60) + ':' + String(seconds % 60).padStart(2, '0')
}
export function times(frame: Frame, elapsed: number) {
  return frame.values.map((v, i) =>
    i === frame.seat && frame.running ? Math.max(0, v - elapsed) : v,
  )
}
export function validate(input: unknown): input is Frame {
  if (!input || typeof input !== 'object') return false
  const frame = input as Frame
  return (
    Array.isArray(frame.values) &&
    frame.values.length >= 2 &&
    frame.values.length <= 128 &&
    frame.values.every((n) => Number.isFinite(n) && n >= 0) &&
    Number.isInteger(frame.seat) &&
    frame.seat >= 0 &&
    frame.seat < frame.values.length &&
    (frame.audience === undefined ||
      ['players', 'spectators', 'analysis'].includes(frame.audience)) &&
    (frame.recent === undefined || shortList(frame.recent)) &&
    (frame.status === undefined || typeof frame.status === 'string') &&
    (frame.analysis === undefined ||
      (frame.audience === 'analysis' &&
        !!frame.analysis &&
        Array.isArray(frame.analysis.rates) &&
        frame.analysis.rates.length === frame.values.length &&
        frame.analysis.rates.every((r) => Number.isFinite(r) && r >= 0 && r <= 100) &&
        shortList(frame.analysis.moves))) &&
    (frame.score === undefined || validScore(frame.score, frame.values.length)) &&
    typeof frame.running === 'boolean' &&
    !!frame.reading &&
    [frame.reading.number, frame.reading.verdict, frame.reading.detail].every(
      (s) => typeof s === 'string',
    ) &&
    typeof frame.reading.prime === 'boolean' &&
    typeof frame.reading.mistake === 'boolean'
  )
}

function shortList(value: unknown) {
  return (
    Array.isArray(value) && value.length <= 3 && value.every((item) => typeof item === 'string')
  )
}

function validScore(score: PublicScore, seats: number) {
  return (
    !!score &&
    typeof score.revolution === 'boolean' &&
    Number.isInteger(score.count) &&
    score.count >= 0 &&
    score.count <= 128 &&
    typeof score.value === 'string' &&
    (score.count === 0 ? score.value === '' : /^[1-9][0-9]{0,255}$/.test(score.value)) &&
    Array.isArray(score.places) &&
    score.places.length < seats &&
    new Set(score.places).size === score.places.length &&
    score.places.every((i) => Number.isInteger(i) && i >= 0 && i < seats)
  )
}

// Only reinterpret an explicitly separated group of ranks. Preserve compact
// decimal input, e.g. 1213 is four cards, 12 13 is two. Formula operators
// and the value of a joker are independent of the chosen card boundaries.
export function scoreInput(input: string) {
  const source = input
    .replace(/[⁰¹²³⁴⁵⁶⁷⁸⁹]+/g, '^$&')
    .normalize('NFKC')
    .toUpperCase()
    .replaceAll('×', '*')
  return normalize(
    source
      .split(/([=*^])/)
      .map((group) => {
        const parts = group.trim().split(/[\s・·、,]+/)
        if (parts.length < 2 || !parts.every((p) => /^(?:[A2-9TJQKX1]|1[0-3])$/.test(p)))
          return group
        return parts.map((p) => (/^\d+$/.test(p) ? ranks[Number(p) - 1] : p)).join('')
      })
      .join(''),
  )
}

function scoreFaces(raw: string) {
  return raw.replaceAll('10', 'T').replaceAll('1', 'A')
}

export function scorePreview(input: string) {
  const faces = scoreFaces(input)
  if (!/^[A2-9TJQKX=*^]+$/.test(faces)) return ''
  const count = faces.replace(/[=*^]/g, '').length
  return count ? faces + '（' + count + '枚）' : ''
}

export function declared(input: string, jokers: number[]) {
  let i = 0
  const raw = normalize(input)
  if (raw === 'X') return { expression: raw, record: raw }
  if (
    raw.split('X').length - 1 !== jokers.length ||
    jokers.some((j) => !Number.isInteger(j) || j < 0 || j > 13)
  )
    throw new Error('ジョーカーの値を0〜13から選んでください。')
  const expression = raw.replaceAll('X', () => String(jokers[i++]))
  // Preserve explicit card boundaries. The only literal 0 available on a
  // decimal card face occurs in 10 (T). Standalone 0 requires a joker.
  const record =
    scoreFaces(raw) + jokers.map((j) => '|X=' + (j === 0 ? '0' : ranks[j - 1])).join('')
  return { expression, record }
}

export function download(text: string, title: string) {
  const href = URL.createObjectURL(new Blob([text + '\n'], { type: 'text/plain;charset=utf-8' }))
  const link = document.createElement('a')
  link.download = (title || 'QK++ 数譜') + '.txt'
  link.href = href
  link.click()
  setTimeout(() => URL.revokeObjectURL(href), 1000)
}

// If browser storage is full or blocked, still let a scorekeeper transfer
// and download the current sheet without leaving the running SPA.
const unsaved = new Map<string, Sheet>()
const keyFor = (owner: string) => (owner === 'guest' ? 'sheet' : 'sheet.work.' + owner)
export function draft(owner = ownerOf(get(me))): Sheet {
  return (
    unsaved.get(owner) ??
    cached(keyFor(owner), { title: '', text: '', members: {}, offline: false })
  )
}
export function saveDraft(sheet: Sheet, owner = ownerOf(get(me))) {
  const stored = remember(keyFor(owner), sheet)
  if (stored) unsaved.delete(owner)
  else unsaved.set(owner, sheet)
  return stored
}
