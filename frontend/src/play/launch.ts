import { get } from 'svelte/store'
import { go, identityVersion, me } from '../app'
import type { Settings } from '../rules/types'

export type RuleLaunch = {
  owner: string
  title: string
  settings: Settings
  seats: number
}

// The editor's working title can be private. Keep both it and the unshared
// rule in this tab and use a separate, initially empty public room title.
let pending: { target: string; value: RuleLaunch; identity: number } | undefined
export function clearPlay() {
  pending = undefined
  window.removeEventListener('hashchange', checkTarget)
}
function checkTarget() {
  if (pending && location.hash !== '#' + pending.target) clearPlay()
}
function move(target: string, value: RuleLaunch) {
  pending = { target, value, identity: get(identityVersion) }
  window.addEventListener('hashchange', checkTarget)
  go(target)
}

export function copyForPlay(settings: Settings, title = '', seats = 2): RuleLaunch {
  return {
    owner: get(me).id,
    title: title.slice(0, 80),
    settings: structuredClone(settings),
    seats: Number.isInteger(seats) ? Math.min(16, Math.max(2, seats)) : 2,
  }
}

export function openPlay(settings: Settings, title = '', seats = 2): void {
  move('/play', copyForPlay(settings, title, seats))
}

export function useInRoom(id: string, value: RuleLaunch) {
  if (get(me).id === value.owner) move('/room/' + id, value)
}

// The route can mount twice while switching between pages of the same lazy
// bundle (e.g. results → lobby). Keep the copy until dismissed or navigated
// away from that exact route. Never hand it to another account or room.
export function receivedPlay(id = '') {
  const next = pending
  if (next && next.identity !== get(identityVersion)) {
    clearPlay()
    return
  }
  if (next?.target === (id ? '/room/' + id : '/play') && next.value.owner === get(me).id)
    return next.value
}
