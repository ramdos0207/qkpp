import { get } from 'svelte/store'
import { call, go, online, me } from '../app'
import type { Position } from '../play/api'

export function editPosition(position: Position) {
  sessionStorage.setItem('qk.edit', JSON.stringify(position))
  go('/learn/editor/replay')
}

export function mark(number: string, kind: 'lookup' | 'factor' | 'learn' = 'lookup', cards = '') {
  if (get(online) && get(me).id) {
    void call('math.mark', { number, kind, cards }).catch(() => {})
  }
}
