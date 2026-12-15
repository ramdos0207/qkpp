import { get } from 'svelte/store'
import { call, go, online, me } from '../app'
import type { Position } from '../play/api'

// Copies from a finished game stay in this tab, scoped to the current
// account. Navigating back to the editor cannot pick up another user's hand.
const incoming = new Map<string, Position>()
export function editPosition(position: Position) {
  const owner = get(me).id || 'guest'
  incoming.set(owner, structuredClone(position))
  try {
    sessionStorage.setItem('qk.edit.' + owner, JSON.stringify(position))
  } catch {
    // Memory is sufficient for navigating within this session.
  }
  go('/learn/editor/replay')
}

export function takePosition(owner: string): Position | undefined {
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
