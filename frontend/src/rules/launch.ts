import { get } from 'svelte/store'
import { go, me } from '../app'
import { modified } from './types'
import type { Settings } from './types'
import type { Scenario } from './samples'

interface Launch {
  owner: string
  mode: 'trial' | 'edit'
  settings: Settings
  title: string
  seats: number
  samples?: Scenario[]
}

let pending: Launch | undefined

// A room can send its rule settings. The position lab can additionally
// include a declaration or a suite of scenarios, all in memory. Never include room
// ids, invite credentials, private hands or user identities in the URL.
export function openRuleEditor(
  settings: Settings,
  mode: Launch['mode'],
  title: string,
  seats: number,
  samples?: Scenario[],
) {
  if (!samples && !modified(settings)) {
    const path = mode === 'trial' ? 'trial' : 'compose'
    go(`/rules/${path}/${settings.preset}/${settings.presetVersion}/${seats}`)
    return
  }
  pending = {
    owner: get(me).id,
    mode,
    settings: structuredClone(settings),
    title: title.slice(0, 40),
    seats: Math.max(2, Math.min(seats, 16)),
    samples: samples && structuredClone(samples),
  }
  go('/rules/position')
}

export function takeLaunch() {
  const next = pending
  pending = undefined
  if (next?.owner === get(me).id) return next
}
