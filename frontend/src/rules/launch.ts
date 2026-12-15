import { get } from 'svelte/store'
import { go, me } from '../app'
import type { Settings } from './types'

interface Launch {
  owner: string
  mode: 'trial' | 'edit'
  settings: Settings
  title: string
  seats: number
}

let pending: Launch | undefined

// Only a copy of the public rule settings crosses over from the room.
// Keep room ids, invite credentials, hands and user identities out of the URL.
export function openRuleEditor(
  settings: Settings,
  mode: Launch['mode'],
  title: string,
  seats: number,
) {
  pending = {
    owner: get(me).id,
    mode,
    settings: structuredClone(settings),
    title: title.slice(0, 40),
    seats: Math.max(2, Math.min(seats, 16)),
  }
  go('/rules')
}

export function takeLaunch() {
  const next = pending
  pending = undefined
  if (next?.owner === get(me).id) return next
}
