import type { Active } from './api'
import type { Settings, View } from '../rules/types'

export function localTable(
  view: View,
  settings: Settings,
  names: string[],
  title: string,
  seat = view.turn,
): Active {
  const players = names.map((name, i) => ({
    name,
    uid: 'seat-' + i,
    icon: '',
    handle: '',
    guest: true,
    level: 0,
    wins: 0,
    ready: true,
  }))
  return {
    id: 'local',
    host: '',
    now: 0,
    me: seat,
    players,
    view,
    previous: [],
    round: 1,
    phase: view.finished ? 'finished' : 'playing',
    setupRevision: 0,
    official: false,
    custom: false,
    practice: false,
    practiceFrom: 0,
    label: title,
    tournament: false,
    paused: false,
    rematch: null,
    config: {
      settings,
      capacity: players.length,
      first: view.turn,
      access: 'private',
      club: '',
      ranked: false,
      spectatorHands: false,
      title,
      clock: { mode: 'none', seconds: 60, increment: 0 },
    },
  }
}

// Learning tasks reuse the live composer. They can restrict available actions,
// give feedback on a wrong size or order, and support offline answers.
export type Exercise = {
  draw: boolean
  pass: boolean
  drawLabel?: string
  offline?: boolean
  feedback?: boolean
}
