import { get } from 'svelte/store'
import { go, me } from '../app'
import type { Settings } from '../rules/types'

export type RuleLaunch = {
  owner: string
  title: string
  settings: Settings
  seats: number
}

// The editor's working title can be private. Keep both it and the unshared
// rule in this tab and use a separate, initially empty public room title.
let pending: { target: string; value: RuleLaunch } | undefined
function clear() {
  pending = undefined
  window.removeEventListener('hashchange', checkTarget)
}
function checkTarget() {
  if (pending && location.hash !== '#' + pending.target) clear()
}
function move(target: string, value: RuleLaunch) {
  pending = { target, value }
  window.addEventListener('hashchange', checkTarget)
  go(target)
}

export function openPlay(settings: Settings, title = '', seats = 2): void {
  move('/play', {
    owner: get(me).id,
    title: title.slice(0, 80),
    settings: structuredClone(settings),
    seats: Number.isInteger(seats) ? Math.min(16, Math.max(2, seats)) : 2,
  })
}

export function useInRoom(id: string, value: RuleLaunch) {
  if (get(me).id === value.owner) move('/room/' + id, value)
}

export function takePlay(id = '') {
  const next = pending
  clear()
  if (next?.target === (id ? '/room/' + id : '/play') && next.value.owner === get(me).id)
    return next.value
}
