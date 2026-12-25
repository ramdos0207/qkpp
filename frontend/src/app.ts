import { queueRefresh } from './play/refresh'
import { isUnknownLesson } from './destinations'
import { defaults, ink, normalize, quietNow, readable, type Preferences } from './preferences'
export * from './preferences'
import { get, writable } from 'svelte/store'

export type Identity = { id: string; name: string; handle: string; icon: string; iconUrl?: string }
export type Me = Identity & {
  guest: boolean
  providers: Provider[]
  hasPassword: boolean
  emailVerified: boolean
  email?: string
  favorite?: string
  bio?: string
  privacy?: Record<string, string>
  admin: boolean
  clubs: { id: string; name: string }[]
  friends: Identity[]
  unread: number
  prefs?: Partial<Preferences>
  lastNotice?: { id: string; kind: string; message: string; path: string; at: number }
}
const guest: Me = {
  id: '',
  name: 'ゲスト',
  handle: '',
  icon: '',
  guest: true,
  providers: [],
  hasPassword: false,
  emailVerified: false,
  admin: false,
  clubs: [],
  friends: [],
  unread: 0,
}
export const me = writable<Me>(guest)
export type Provider = 'google' | 'x'
type Auth = { providers: Provider[]; mail: boolean; emailRegistration: boolean; confirmed: boolean }
export const authConfig = writable<Auth>({
  providers: [],
  mail: false,
  emailRegistration: false,
  confirmed: false,
})
// A reconnect can switch identities when another tab closes a session.
// Remount once per switch so open forms and previous results cannot carry over.
export const identityVersion = writable(0)
export const online = writable(false)
export const revision = writable(0)
export const lobbyRevision = writable(0)
export const tableRevision = writable(0)
export const noticeRevision = writable(0)
// All daily deals and provisional guest records roll over at midnight JST.
// Keep a long-lived tab current even if the browser suspended its timers.
const dayMs = 86400000
const dayInJapan = () => Math.floor((Date.now() + 9 * 3600000) / dayMs)
export const jstDay = writable(dayInJapan())
let dayTimer: number
function checkDay() {
  clearTimeout(dayTimer)
  const day = dayInJapan()
  if (day !== get(jstDay)) {
    jstDay.set(day)
    refresh()
  }
  dayTimer = window.setTimeout(checkDay, (day + 1) * dayMs - 9 * 3600000 - Date.now() + 1200)
}
export const ready = writable(false)
// Bookmarked form URLs open over the current page, or home on a fresh load.
function openFeedbackLink(previousUrl = '#/') {
  if (location.hash !== '#/feedback') return false
  history.replaceState(history.state, '', previousUrl)
  return true
}
export const feedbackOpen = writable(openFeedbackLink())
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
window.addEventListener('hashchange', (event) => {
  const feedback = openFeedbackLink(event.oldURL)
  feedbackOpen.set(feedback)
  if (feedback) return
  modalNumber.set('')
  banner.set(null)
  route.set(parts())
  window.scrollTo(0, 0)
})
// Keep the version in the key so an open tab cannot overwrite a newer format.
export function storageKey(key: string) {
  return 'qk.v1.' + key
}

export function cached<T>(key: string, fallback: T): T {
  try {
    return JSON.parse(localStorage.getItem(storageKey(key)) || 'null') ?? fallback
  } catch {
    return fallback
  }
}
export function remember(key: string, data: unknown) {
  try {
    localStorage.setItem(storageKey(key), JSON.stringify(data))
    return true
  } catch {
    return false
  }
}
export const prefs = writable<Preferences>(normalize(cached('prefs', {})))
const media = window.matchMedia('(prefers-color-scheme: dark)')
function apply(p: Preferences) {
  const dark = p.theme === 'dark' || (p.theme === 'system' && media.matches)
  const root = document.documentElement
  root.dataset.theme = dark ? 'dark' : 'light'
  root.dataset.contrast = p.highContrast ? 'high' : 'normal'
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
export function sound(kind: 'turn' | 'card' | 'win' | 'error' | 'tap' | 'clock') {
  const p = get(prefs)
  if (quietNow(p) || (!p.cardSounds && (kind === 'card' || kind === 'tap'))) return
  const volume = p.volume
  const tones = {
    turn: [523, 784],
    card: [330],
    win: [523, 659, 784, 1047],
    error: [196, 147],
    tap: [440],
    clock: [880, 660, 880],
  }[kind]
  tones.forEach((n, i) => note(n, tones.length > 1 ? 0.5 : 0.11, volume, i * 0.105))
}
let beat = 0
for (const event of ['pointerdown', 'keydown'])
  document.addEventListener(event, initAudio, { once: true })
const songs = {
  study: {
    notes: [392, 494, 587, 740, 659, 587, 494, 440, 330, 392, 494, 587, 554, 440, 330, 294],
    bass: [98, 110, 82, 73],
  },
  table: {
    notes: [440, 554, 659, 0, 494, 587, 740, 659, 554, 440, 0, 330, 370, 415, 494, 0],
    bass: [110, 123, 138, 103],
  },
  evening: {
    notes: [311, 0, 466, 523, 587, 0, 466, 0, 392, 349, 311, 0, 262, 294, 349, 0],
    bass: [78, 116, 98, 87],
  },
}
setInterval(() => {
  const p = get(prefs)
  const volume = p.music
  if (!volume || document.hidden || quietNow(p)) return
  if (p.musicInPlay && !['room', 'watch', 'replay'].includes(get(route)[0])) return
  const song = songs[p.musicTheme]
  const pitch = song.notes[beat % 16]
  if (pitch) note(pitch, 1.7, volume * 0.34)
  if (beat % 4 === 0) note(song.bass[(beat / 4) % 4], 3.2, volume * 0.5)
  beat++
}, 640)

type PlayChange = { table: boolean; lobby: boolean; notices: boolean }
export class ComputeBusyError extends Error {}

type Reply = {
  id: number
  ok: boolean
  error?: string
  code?: 'compute_busy'
  data: any
  changed?: boolean
  play?: PlayChange
}
let socket: WebSocket | undefined
let generation = 0
export const connectionId = () => generation
let handshake: number | undefined
let probe: number | undefined
let lastFrame = 0
let paused = false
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
    const ws = socket
    if (!ws || ws.readyState !== WebSocket.OPEN) {
      reject(new Error('接続していません。通信が戻ってからお試しください。'))
      return
    }
    const id = ++seq
    const payload = JSON.stringify({ id, op, data })
    // An oversized frame would disconnect the entire tab and discard its trials.
    if (payload.length > 48 * 1024 && new TextEncoder().encode(payload).length > 192 * 1024) {
      reject(new Error('送信できる容量を超えました。入力を減らしてお試しください。'))
      return
    }
    const timer = window.setTimeout(() => {
      pending.delete(id)
      reject(new Error('応答がありません。再接続後に操作結果を確認してください。'))
      if (ws === socket) disconnect()
    }, 30000)
    pending.set(id, { resolve, reject, timer })
    try {
      ws.send(payload)
    } catch {
      disconnect()
    }
  })
}
let lastNotice = ''
let lastNoticeTime = 0
let turnPopup: { id: string; path: string } | undefined
function updateMe(user: Me, initial = false) {
  const prev = get(me)
  const switched = prev.id && (user.id !== prev.id || user.guest !== prev.guest)
  if (switched) {
    feedbackOpen.set(false)
    modalNumber.set('')
    modalOwner.set('')
    banner.set(null)
    identityVersion.update((n) => n + 1)
  }
  if (
    user.id !== prev.id ||
    user.guest !== prev.guest ||
    (!user.guest && JSON.stringify(user.prefs) !== JSON.stringify(prev.prefs))
  )
    prefs.set(normalize(user.guest ? cached('prefs', {}) : (user.prefs ?? {})))
  if (switched) {
    lastNotice = ''
    lastNoticeTime = 0
    turnPopup = undefined
  }
  me.set(user)
  const n = user.lastNotice
  if (turnPopup && turnPopup.id !== n?.id) {
    if (get(banner)?.path === turnPopup.path) banner.set(null)
    turnPopup = undefined
  }
  if (n) {
    const p = get(prefs)
    const turn = n.kind === 'turn' || n.kind === 'async'
    const here = get(route)
    // The table has its own audio, timer and desktop notifications.
    const atTable = turn && here[0] === 'room' && n.path === '/room/' + here[1]
    if (
      !initial &&
      !isUnknownLesson(n.path) &&
      here[0] !== 'overlay' &&
      !atTable &&
      n.id !== lastNotice &&
      n.at >= lastNoticeTime &&
      !quietNow(p) &&
      p[n.kind as keyof Preferences] !== false
    ) {
      toast(n.message, false, n.path)
      if (turn) {
        turnPopup = { id: n.id, path: n.path }
        sound('turn')
      }
      const tag = turn ? 'turn-' + n.path.split('/').at(-1) : n.id
      showDesktopNotice(n.message, tag, () => go(n.path))
    }
    lastNotice = n.id
    lastNoticeTime = Math.max(lastNoticeTime, n.at)
  }
}

export function showDesktopNotice(body: string, tag: string, onClick?: () => void) {
  const p = get(prefs)
  if (
    !document.hidden ||
    !p.desktop ||
    quietNow(p) ||
    !('Notification' in window) ||
    Notification.permission !== 'granted'
  )
    return
  try {
    const notice = new Notification('QK++', { body, icon: '/icon.svg', tag })
    notice.onclick = () => {
      window.focus()
      onClick?.()
    }
  } catch {
    /* Mobile browsers may require a service worker. */
  }
}
const accountRefresh = queueRefresh(async () => {
  if (get(online)) updateMe(await call<Me>('me'))
})
let refreshTimer: number | undefined
let full = false
let pendingPlay: PlayChange = { table: false, lobby: false, notices: false }
function publish(play?: PlayChange) {
  if (!play) revision.update((n) => n + 1)
  if (!play || play.table) tableRevision.update((n) => n + 1)
  if (!play || play.lobby) lobbyRevision.update((n) => n + 1)
  if (!play || play.notices) noticeRevision.update((n) => n + 1)
}
function refresh(play?: PlayChange) {
  // Merge hints during a burst. A full refresh always takes precedence.
  if (!play) full = true
  else {
    pendingPlay.table ||= play.table
    pendingPlay.lobby ||= play.lobby
    pendingPlay.notices ||= play.notices
  }
  if (refreshTimer !== undefined) return
  refreshTimer = window.setTimeout(() => {
    refreshTimer = undefined
    const changes = full ? undefined : pendingPlay
    full = false
    pendingPlay = { table: false, lobby: false, notices: false }
    if (!get(online)) return
    publish(changes)
    if (!changes || changes.notices) void accountRefresh.load().catch(() => {})
  }, 120)
}
checkDay()
// Never replay writes automatically. An absent reply can mean a committed
// move whose acknowledgement was lost. Refresh the table on a new socket.
function disconnect() {
  generation++
  clearTimeout(reconnectTimer)
  clearTimeout(handshake)
  clearTimeout(probe)
  probe = undefined
  const ws = socket
  socket = undefined
  ws?.close()
  for (const task of pending.values()) {
    clearTimeout(task.timer)
    task.reject(new Error('接続が切れました。再接続後に状態を確認してください。'))
  }
  pending.clear()
  online.set(false)
  // Keep the identity for reconnect detection, but discard the private address.
  if (get(me).email) me.update((user) => ({ ...user, email: '' }))
  connecting = false
  ready.set(true)
  if (paused) return
  reconnectTimer = window.setTimeout(connect, delay)
  delay = Math.min(delay * 1.6, 15000)
}
async function postAuth(path: string, action: string, fields: object) {
  const response = await fetch(path, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ action, ...fields }),
    signal: AbortSignal.timeout(15000),
  })
  if (!response.headers.get('content-type')?.includes('application/json'))
    throw new Error('サーバーに接続できません。時間をおいてお試しください。')
  const reply: Reply & { auth?: Auth } = await response.json()
  if (!reply.ok) throw new Error(reply.error)
  return reply
}
export async function account(action: string, fields: object = {}) {
  const reply = await postAuth('/api/session', action, fields)
  if (reply.auth) authConfig.set(reply.auth)
  return reply.data as Me
}
export async function requestCode(email: string, reset: boolean) {
  await postAuth('/api/mail', reset ? 'reset' : 'verify', { email })
}
export async function authUrl(
  provider: Provider,
  action: 'login' | 'link' | 'confirm' | 'delete',
  password: string,
): Promise<string> {
  const fields = action === 'login' ? { prefs: get(prefs) } : action === 'link' ? { password } : {}
  const reply = await postAuth('/api/auth/' + provider, action, fields)
  return reply.data.url
}
export async function connect() {
  if (paused || connecting || socket) return
  connecting = true
  const attempt = ++generation
  clearTimeout(reconnectTimer)
  try {
    const user = await account('start')
    if (generation !== attempt) return
    const ws = (socket = new WebSocket(
      (location.protocol === 'https:' ? 'wss://' : 'ws://') + location.host + '/api/ws',
    ))
    handshake = window.setTimeout(() => {
      if (ws === socket && ws.readyState !== WebSocket.OPEN) disconnect()
    }, 10000)
    ws.onopen = () => {
      if (ws !== socket) return
      clearTimeout(handshake)
      lastFrame = performance.now()
      delay = 500
      connecting = false
      updateMe(user, true)
      online.set(true)
      ready.set(true)
      refresh()
    }
    ws.onmessage = ({ data }) => {
      if (ws !== socket) return
      lastFrame = performance.now()
      const message: Reply = JSON.parse(data)
      if (message.changed) {
        refresh(message.play)
        return
      }
      const task = pending.get(message.id)
      if (!task) return
      pending.delete(message.id)
      clearTimeout(task.timer)
      if (message.ok) task.resolve(message.data)
      else if (message.code === 'compute_busy') task.reject(new ComputeBusyError(message.error))
      else task.reject(new Error(message.error))
    }
    ws.onclose = () => {
      if (ws === socket) disconnect()
    }
  } catch {
    if (generation === attempt) disconnect()
  }
}

// A suspended phone can wake up with an OPEN socket on an expired route.
// Ask the server before relying on it, without repeating any player action.
function verifyConnection() {
  const ws = socket
  if (!ws || ws.readyState !== WebSocket.OPEN) {
    if (ws && ws.readyState >= WebSocket.CLOSING) disconnect()
    void connect()
    return
  }
  if (probe !== undefined) return
  probe = window.setTimeout(() => {
    if (socket === ws) disconnect()
  }, 7000)
  call<Me>('me')
    .then((user) => {
      if (socket !== ws) return
      clearTimeout(probe)
      probe = undefined
      updateMe(user)
      publish()
    })
    .catch(() => {
      if (socket === ws) disconnect()
    })
}
window.addEventListener('offline', disconnect)
window.addEventListener('online', verifyConnection)
window.addEventListener('pageshow', () => {
  paused = false
  verifyConnection()
})
window.addEventListener('pagehide', () => {
  paused = true
  disconnect()
})
document.addEventListener('visibilitychange', () => {
  if (!document.hidden) {
    checkDay()
    verifyConnection()
  }
})
window.setInterval(() => {
  if (
    !document.hidden &&
    get(online) &&
    performance.now() - lastFrame > 15000 &&
    ['room', 'watch', 'overlay'].includes(get(route)[0])
  )
    verifyConnection()
}, 10000)
const formatter = (short: boolean) =>
  new Intl.DateTimeFormat('ja-JP', {
    year: short ? undefined : 'numeric',
    month: 'numeric',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  })
const formats = [formatter(false), formatter(true)]
export const dateText = (ms: number, short = false) => formats[short ? 1 : 0].format(ms)
