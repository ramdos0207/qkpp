import { get } from 'svelte/store'
import { go, me } from '../app'
import { modified } from './types'
import type { Settings, View, MoveRecord } from './types'
import type { Scenario } from './samples'

/** Private end-of-game material. Kept apart from drafts and exported cases. */
export interface RecordTrial {
  initial: Pick<View, 'hands' | 'field' | 'turn' | 'revolution'> & { deck: string[] }
  steps: MoveRecord[]
  rank: number[]
  cursor: number
  complete: boolean
}

interface Launch {
  owner: string
  mode: 'trial' | 'edit'
  settings: Settings
  title: string
  seats: number
  sample?: Scenario | Scenario[]
  match?: RecordTrial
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
  sample?: Scenario | Scenario[],
  match?: RecordTrial,
) {
  if (!sample && !match && !modified(settings)) {
    go('/rules/' + mode + '/' + settings.preset + '/' + seats)
    return
  }
  pending = {
    owner: get(me).id,
    mode,
    settings: structuredClone(settings),
    title: title.slice(0, 40),
    seats: Math.max(2, Math.min(seats, 16)),
    sample: sample && structuredClone(sample),
    match: match && structuredClone(match),
  }
  go('/rules/position')
}

export function takeLaunch() {
  const next = pending
  pending = undefined
  if (next?.owner === get(me).id) return next
}
