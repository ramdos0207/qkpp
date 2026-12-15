import { get, writable } from 'svelte/store'

export type Identity = { id: string; name: string; handle: string; icon: string }
export type Me = Identity & {
  guest: boolean
  email?: string
  favorite?: string
  bio?: string
  privacy?: Record<string, string>
  admin: boolean
  clubs: { id: string; name: string }[]
  friends: Identity[]
  unread: number
  prefs?: Partial<Preferences>
  lastNotice?: { id: string; kind: string; message: string; path: string }
}
export type Preferences = {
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
  desktop: boolean
  motion: boolean
  smartHints: boolean
  liveClock: boolean
  cardSize: number
}
export const defaults: Preferences = {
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
  desktop: false,
  motion: true,
  smartHints: true,
  liveClock: true,
  cardSize: 100,
}
const guest: Me = {
  id: '',
  name: 'ゲスト',
  handle: '',
  icon: '',
  guest: true,
  admin: false,
  clubs: [],
  friends: [],
  unread: 0,
}
export const me = writable<Me>(guest)
export const online = writable(false)
export const revision = writable(0)
export const ready = writable(false)
const parts = () =>
  location.hash
    .replace(/^#\/?/, '')
    .split('/')
    .map((s) => {
      try {
        return decodeURIComponent(s)
      } catch {
        return ''
      }
    })
export const route = writable(parts())
export function go(path: string) {
  location.hash = path
}
export const modalNumber = writable('')
export const modalOwner = writable('')
export function numberInfo(value: string, owner = '') {
  modalOwner.set(owner)
  modalNumber.set(value)
}
export const banner = writable<{ message: string; error: boolean; path?: string } | null>(null)
let toastTimer: number
export function toast(message: string, error = false, path?: string) {
  clearTimeout(toastTimer)
  banner.set({ message, error, path })
  toastTimer = window.setTimeout(() => banner.set(null), error || path ? 8000 : 3500)
}
window.addEventListener('hashchange', () => {
  modalNumber.set('')
  banner.set(null)
  route.set(parts())
  window.scrollTo(0, 0)
})
export function cached<T>(key: string, fallback: T): T {
  try {
    return JSON.parse(localStorage.getItem('qk.' + key) || 'null') ?? fallback
  } catch {
    return fallback
  }
}
export function remember(key: string, data: unknown) {
  try {
    localStorage.setItem('qk.' + key, JSON.stringify(data))
  } catch {
    /* Private browsing */
  }
}
export function normalize(data: Partial<Preferences>) {
  const p = { ...defaults }
  for (const key of Object.keys(p) as (keyof Preferences)[]) {
    const value = data?.[key]
    if (typeof value === typeof defaults[key]) Object.assign(p, { [key]: value })
  }
  for (const k of ['accent', 'tertiary'] as const)
    if (!/^#[a-f0-9]{6}$/i.test(p[k])) p[k] = defaults[k]
  for (const k of ['volume', 'music'] as const) p[k] = Math.min(100, Math.max(0, p[k]))
  for (const k of ['textSize', 'cardSize'] as const) p[k] = Math.min(150, Math.max(80, p[k]))
  return p
}
export const prefs = writable<Preferences>(normalize(cached('prefs', {})))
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
const media = window.matchMedia('(prefers-color-scheme: dark)')
function apply(p: Preferences) {
  const dark = p.theme === 'dark' || (p.theme === 'system' && media.matches)
  const root = document.documentElement
  root.dataset.theme = dark ? 'dark' : 'light'
  root.dataset.motion = p.motion ? 'on' : 'off'
  root.style.fontSize = p.textSize + '%'
  const fill = dark && p.accent === defaults.accent ? '#59ce80' : p.accent
  for (const [name, value] of Object.entries({
    'accent-fill': fill,
    'on-accent': ink(fill),
    accent: readable(fill, dark ? '#202823' : '#f5f7f6'),
    tertiary: p.tertiary,
    'on-tertiary': ink(p.tertiary),
    'card-scale': String(p.cardSize / 100),
  }))
    root.style.setProperty('--' + name, value)
  document.querySelector('meta[name=theme-color]')?.setAttribute('content', fill)
}
prefs.subscribe(apply)
media.addEventListener('change', () => apply(get(prefs)))

let audio: AudioContext | undefined
function initAudio() {
  if (!window.AudioContext) return
  audio ??= new AudioContext()
  if (audio.state === 'suspended') void audio.resume()
}
function note(hz: number, duration: number, volume: number, offset = 0) {
  if (!volume || !audio || audio.state !== 'running') return
  const start = audio.currentTime + offset
  const oscillator = audio.createOscillator(),
    gain = audio.createGain()
  oscillator.frequency.value = hz
  oscillator.connect(gain).connect(audio.destination)
  gain.gain.setValueAtTime(0, start)
  gain.gain.linearRampToValueAtTime(volume / 500, start + 0.012)
  gain.gain.exponentialRampToValueAtTime(0.0001, start + duration)
  oscillator.start(start)
  oscillator.stop(start + duration + 0.01)
}
export function sound(kind: 'turn' | 'card' | 'win' | 'error' | 'tap') {
  const volume = get(prefs).volume
  const tones = {
    turn: [523, 784],
    card: [330],
    win: [523, 659, 784, 1047],
    error: [196, 147],
    tap: [440],
  }[kind]
  tones.forEach((n, i) => note(n, tones.length > 1 ? 0.5 : 0.11, volume, i * 0.105))
}
let beat = 0
for (const event of ['pointerdown', 'keydown'])
  document.addEventListener(event, initAudio, { once: true })
setInterval(() => {
  const volume = get(prefs).music
  if (!volume || document.hidden) return
  const melody = [392, 494, 587, 740, 659, 587, 494, 440, 330, 392, 494, 587, 554, 440, 330, 294]
  note(melody[beat % 16], 1.7, volume * 0.34)
  if (beat % 4 === 0) note([98, 110, 82, 73][(beat / 4) % 4], 3.2, volume * 0.5)
  beat++
}, 640)

type Reply = { id: number; ok: boolean; error?: string; data: any; changed?: boolean }
let socket: WebSocket | undefined
let connecting = false,
  reconnectTimer: number,
  delay = 500,
  seq = 0
const pending = new Map<
  number,
  { resolve: (data: any) => void; reject: (error: Error) => void; timer: number }
>()
export function call<T = any>(op: string, data: object = {}): Promise<T> {
  return new Promise((resolve, reject) => {
    if (!socket || socket.readyState !== WebSocket.OPEN) {
      reject(new Error('接続していません。通信が戻ってからお試しください。'))
      return
    }
    const id = ++seq
    const payload = JSON.stringify({ id, op, data })
    const timer = window.setTimeout(() => {
      pending.delete(id)
      reject(new Error('応答がありません。接続を確認して画面を更新してください。'))
    }, 30000)
    pending.set(id, { resolve, reject, timer })
    socket.send(payload)
  })
}
let lastNotice = ''
function updateMe(user: Me, initial = false) {
  const prev = get(me)
  if (
    user.id !== prev.id ||
    user.guest !== prev.guest ||
    (!user.guest && JSON.stringify(user.prefs) !== JSON.stringify(prev.prefs))
  )
    prefs.set(normalize(user.guest ? cached('prefs', {}) : (user.prefs ?? {})))
  if (initial || user.id !== prev.id) lastNotice = ''
  me.set(user)
  const n = user.lastNotice
  if (n) {
    const p = get(prefs)
    if (!initial && n.id !== lastNotice && p[n.kind as keyof Preferences] !== false) {
      toast(n.message, false, n.path)
      if (
        document.hidden &&
        p.desktop &&
        'Notification' in window &&
        Notification.permission === 'granted'
      ) {
        try {
          const notice = new Notification('QK++', { body: n.message, icon: '/icon.svg', tag: n.id })
          notice.onclick = () => {
            window.focus()
            go(n.path)
          }
        } catch {
          /* Mobile browsers may require a service worker. */
        }
      }
    }
    lastNotice = n.id
  }
}
let refreshTimer: number | undefined
function refresh() {
  // Trailing-only debounce can starve the table on a busy site.
  if (refreshTimer !== undefined) return
  refreshTimer = window.setTimeout(() => {
    refreshTimer = undefined
    if (!get(online)) return
    revision.update((n) => n + 1)
    call<Me>('me')
      .then((user) => updateMe(user))
      .catch(() => {})
  }, 120)
}
function retry() {
  online.set(false)
  connecting = false
  ready.set(true)
  clearTimeout(reconnectTimer)
  reconnectTimer = window.setTimeout(connect, delay)
  delay = Math.min(delay * 1.6, 15000)
}
export async function account(action: string, fields: object = {}) {
  const response = await fetch('/api/session', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ action, ...fields }),
    signal: AbortSignal.timeout(15000),
  })
  if (!response.headers.get('content-type')?.includes('application/json'))
    throw new Error('サーバーに接続できません。時間をおいてお試しください。')
  const reply: Reply = await response.json()
  if (!reply.ok) throw new Error(reply.error)
  return reply.data as Me
}
export async function connect() {
  if (connecting || socket?.readyState === WebSocket.OPEN) return
  connecting = true
  clearTimeout(reconnectTimer)
  try {
    const user = await account('start')
    updateMe(user, true)
    const ws = (socket = new WebSocket(
      (location.protocol === 'https:' ? 'wss://' : 'ws://') + location.host + '/api/ws',
    ))
    const timer = window.setTimeout(() => {
      if (ws.readyState === WebSocket.CONNECTING) ws.close()
    }, 10000)
    ws.onopen = () => {
      clearTimeout(timer)
      delay = 500
      connecting = false
      online.set(true)
      ready.set(true)
      refresh()
    }
    ws.onmessage = ({ data }) => {
      const message: Reply = JSON.parse(data)
      if (message.changed) {
        refresh()
        return
      }
      const task = pending.get(message.id)
      if (!task) return
      pending.delete(message.id)
      clearTimeout(task.timer)
      if (message.ok) task.resolve(message.data)
      else task.reject(new Error(message.error))
    }
    ws.onclose = () => {
      clearTimeout(timer)
      if (ws !== socket) return
      for (const task of pending.values()) {
        clearTimeout(task.timer)
        task.reject(new Error('接続が切れました。再接続後に状態を確認してください。'))
      }
      pending.clear()
      retry()
    }
  } catch {
    retry()
  }
}
window.addEventListener('online', connect)
window.addEventListener('pageshow', connect)
window.addEventListener('pagehide', () => socket?.close())
document.addEventListener('visibilitychange', () => {
  if (!document.hidden) {
    if (get(online)) refresh()
    else void connect()
  }
})
export const dateText = (ms: number, short = false) =>
  new Intl.DateTimeFormat('ja-JP', {
    year: short ? undefined : 'numeric',
    month: 'numeric',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  }).format(ms)
