import type { Player } from './api'
import type { MoveRecord } from '../rules/types'
import { displayName } from './highlights'

// Keys are hexadecimal. A separate ~ segment is local to the display;
// neither the public nor keyed form sends those preferences to the server.
export function streamPath(
  id: string,
  key: string,
  anonymous: boolean,
  hideHands: boolean,
  recent: number,
) {
  const style = (anonymous ? 'n' : '') + (hideHands ? 'h' : '') + (recent || '')
  return '/overlay/' + id + (key ? '/' + key : '') + (style ? '/~' + style : '')
}

export function streamSettings([key = '', settings = '']: string[]) {
  const unkeyed = key.startsWith('~')
  const style = unkeyed ? key : settings
  const flags = style.startsWith('~') ? style.slice(1) : ''
  return {
    key: unkeyed ? '' : key,
    anonymous: flags.includes('n'),
    hideHands: flags.includes('h'),
    recent: flags.includes('5') ? 5 : flags.includes('3') ? 3 : 0,
  }
}

export function maskNames(players: Player[]) {
  return players.map((p, i) => ({
    ...p,
    name: displayName(p, i, true),
    guest: true,
    icon: '',
    iconUrl: undefined,
    handle: '',
  }))
}

// Keep the broadcast safe through the transition to the complete, unmasked
// post-game record. The public declaration stays, draws and penalties do not.
export function publicLine(move: MoveRecord) {
  if (move.action.type === 'give' || move.action.type === 'discard')
    return move.action.cards?.map((card) => card[0]).join('') ?? ''
  if (move.action.type !== 'play') return ''
  return move.text.replace(/,P\([^)]*\)/, '')
}
