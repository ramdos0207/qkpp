import { get } from 'svelte/store'
import { call, go, online, me } from '../app'
import type { Position } from '../play/api'

export function editPosition(position: Position) {
  sessionStorage.setItem('qk.edit', JSON.stringify(position))
  go('/learn/editor/replay')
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
