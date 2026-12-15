import { get } from 'svelte/store'
import { call, go, online, me } from '../app'
import type { Position } from '../play/api'
import type { MoveRecord } from '../rules/types'
import type { Recording } from './position'

export type EditSource = Position & {
  reference?: MoveRecord[]
  study?: { best: Recording; alternative?: MoveRecord[] }
  sheet?: Recording
}

// Copies from a finished game stay in this tab, scoped to the current
// account. Navigating back to the editor cannot pick up another user's hand.
const incoming = new Map<string, EditSource>()
export function editPosition(position: Position, reference?: MoveRecord[]) {
  sendToEditor({ ...position, reference: reference?.slice(0, 32) })
}

// An answered puzzle has a known initial deal. Replaying the whole prefix
// preserves past draws, passes, and the exact order of recycled cards.
export function inspectStudy(position: Position, best: Recording, alternative?: MoveRecord[]) {
  sendToEditor({ ...position, study: { best, alternative } })
}

// A local reconstruction has a known prefix but an incomplete draw pile.
// Do not carry the file name, account names or the unverified suffix over.
export function inspectScore(position: Position, sheet: Recording) {
  sendToEditor({ ...position, reference: sheet.log.slice(0, 32), sheet })
}

function sendToEditor(data: EditSource) {
  const owner = get(me).id || 'guest'
  const payload = structuredClone(data)
  incoming.set(owner, payload)
  try {
    sessionStorage.setItem('qk.edit.' + owner, JSON.stringify(payload))
  } catch {
    // Memory is sufficient for navigating within this session.
  }
  go('/learn/editor/replay')
}

export function takePosition(owner: string): EditSource | undefined {
  let pending = incoming.get(owner)
  incoming.delete(owner)
  try {
    const key = 'qk.edit.' + owner
    pending ??= JSON.parse(sessionStorage.getItem(key) || 'null') || undefined
    sessionStorage.removeItem(key)
  } catch {
    // Some browsers disable session storage entirely.
  }
  return pending
}

export function mark(
  number: string,
  kind: 'lookup' | 'factor' | 'learn' = 'lookup',
  factors: string[] = [],
) {
  if (get(online) && get(me).id && number !== '0' && number !== '1') {
    void call('math.mark', { number, kind, factors: [...new Set(factors)] }).catch(() => {})
  }
}
