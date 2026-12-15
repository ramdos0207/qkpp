import { linkDefaults, selectedLinks } from './destinations'
import { presets, type Preset } from './rules/types'
export type Preferences = {
  homeLinks: string
  homeRooms: number
  botPreset: Preset
  botSeats: number
  findShortcut: boolean
  tableDensity: 'auto' | 'compact' | 'regular'
  hideChat: boolean
  dragSort: boolean
  reviewLevel: number
  replayMs: number
  countdown: number
  vibrate: boolean
  highContrast: boolean
  quiet: boolean
  quietStart: string
  quietEnd: string
  cardSounds: boolean
  musicInPlay: boolean
  musicTheme: 'study' | 'table' | 'evening'
  notation: 'letters' | 'numbers'
  sort: 'asc' | 'desc' | 'suit' | 'manual'
  decimal: boolean
  fourColor: boolean
  keys: boolean
  playKey: string
  passKey: string
  drawKey: string
  confirmPlay: boolean
  confirmPass: boolean
  autoPass: boolean
  theme: 'system' | 'light' | 'dark'
  accent: string
  tertiary: string
  textSize: number
  volume: number
  music: number
  turn: boolean
  async: boolean
  invite: boolean
  event: boolean
  follow: boolean
  club: boolean
  other: boolean
  desktop: boolean
  motion: boolean
  smartHints: boolean
  liveClock: boolean
  cardSize: number
}
export const defaults: Preferences = {
  homeLinks: linkDefaults,
  homeRooms: 10,
  botPreset: 'standard',
  botSeats: 2,
  findShortcut: true,
  tableDensity: 'auto',
  hideChat: false,
  dragSort: true,
  reviewLevel: 5,
  replayMs: 1500,
  countdown: 0,
  vibrate: false,
  highContrast: false,
  quiet: false,
  quietStart: '22:00',
  quietEnd: '07:00',
  cardSounds: true,
  musicInPlay: false,
  musicTheme: 'study',
  notation: 'letters',
  sort: 'asc',
  decimal: true,
  fourColor: false,
  keys: true,
  playKey: 'Enter',
  passKey: 'p',
  drawKey: 'd',
  confirmPlay: false,
  confirmPass: false,
  autoPass: false,
  theme: 'light',
  accent: '#047d2a',
  tertiary: '#ff7f27',
  textSize: 100,
  volume: 25,
  music: 0,
  turn: true,
  async: true,
  invite: true,
  event: true,
  follow: true,
  club: true,
  other: true,
  desktop: false,
  motion: true,
  smartHints: true,
  liveClock: true,
  cardSize: 100,
}
export function normalize(data: Partial<Preferences>) {
  const p = { ...defaults }
  for (const key of Object.keys(p) as (keyof Preferences)[]) {
    const value = data?.[key]
    if (typeof value === typeof defaults[key]) Object.assign(p, { [key]: value })
  }
  for (const k of ['accent', 'tertiary'] as const)
    if (!/^#[a-f0-9]{6}$/i.test(p[k])) p[k] = defaults[k]
  for (const k of ['volume', 'music'] as const) p[k] = Math.min(100, Math.max(0, Math.round(p[k])))
  p.textSize = Math.min(140, Math.max(90, Math.round(p.textSize / 10) * 10))
  p.cardSize = Math.min(140, Math.max(80, Math.round(p.cardSize / 10) * 10))
  for (const k of ['quietStart', 'quietEnd'] as const)
    if (!/^([01][0-9]|2[0-3]):[0-5][0-9]$/.test(p[k])) p[k] = defaults[k]
  for (const k of ['playKey', 'drawKey', 'passKey'] as const) {
    if (!validShortcut(p[k])) p[k] = defaults[k]
    else if (p[k] !== 'Enter') p[k] = p[k].toLowerCase()
  }
  if (![0, 5, 10, 30].includes(p.countdown)) p.countdown = 0
  if (![1, 2, 3, 4, 5].includes(p.reviewLevel)) p.reviewLevel = defaults.reviewLevel
  if (![750, 1500, 3000].includes(p.replayMs)) p.replayMs = defaults.replayMs
  if (!['auto', 'compact', 'regular'].includes(p.tableDensity))
    p.tableDensity = defaults.tableDensity
  if (!['light', 'dark', 'system'].includes(p.theme)) p.theme = defaults.theme
  if (!['study', 'table', 'evening'].includes(p.musicTheme)) p.musicTheme = defaults.musicTheme
  if (!['letters', 'numbers'].includes(p.notation)) p.notation = defaults.notation
  if (!['asc', 'desc', 'suit', 'manual'].includes(p.sort)) p.sort = defaults.sort
  p.homeLinks =
    selectedLinks(p.homeLinks)
      .map((entry) => entry.path)
      .join(',') || linkDefaults
  if (![3, 5, 10, 15, 20].includes(p.homeRooms)) p.homeRooms = defaults.homeRooms
  if (!Object.hasOwn(presets, p.botPreset)) p.botPreset = defaults.botPreset
  if (!Number.isInteger(p.botSeats) || p.botSeats < 2 || p.botSeats > 16)
    p.botSeats = defaults.botSeats
  return p
}
export function luminance(color: string) {
  const [r, g, b] = [1, 3, 5].map((i) => {
    const c = parseInt(color.slice(i, i + 2), 16) / 255
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4
  })
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}
export const ink = (color: string) => (luminance(color) > 0.1791287847 ? '#000000' : '#ffffff')
export function readable(color: string, background: string) {
  const bg = luminance(background)
  const target = bg > 0.18 ? 0 : 255
  for (let n = 0; n <= 100; n++) {
    const adjusted =
      '#' +
      [1, 3, 5]
        .map((i) =>
          Math.round((parseInt(color.slice(i, i + 2), 16) * (100 - n) + target * n) / 100)
            .toString(16)
            .padStart(2, '0'),
        )
        .join('')
    const l = luminance(adjusted)
    if ((Math.max(l, bg) + 0.05) / (Math.min(l, bg) + 0.05) >= 4.5) return adjusted
  }
  return ink(background)
}

export function validShortcut(key: string) {
  return key === 'Enter' || (/^[a-z]$/i.test(key) && !/^[atjqkx]$/i.test(key))
}

// Wall-clock comparison in device local time. Overnight ranges wrap at midnight.
export function quietNow(p: Preferences, time = new Date()) {
  if (!p.quiet) return false
  const current =
    String(time.getHours()).padStart(2, '0') + ':' + String(time.getMinutes()).padStart(2, '0')
  if (p.quietStart < p.quietEnd) return p.quietStart <= current && current < p.quietEnd
  return current >= p.quietStart || current < p.quietEnd
}
