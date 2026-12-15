import { call } from '../app'
import type { Action } from '../rules/types'
import { notation } from '../numbers/notation'

export const noteStates = {
  later: 'あとで解く',
  reviewed: '復習済み',
  keep: 'お気に入り',
}
export type NoteState = keyof typeof noteStates
export type Note = {
  id: string
  index: number
  at: number
  memo: string
  lines?: Action[][]
  lineCount?: number
  state: NoteState
  game: null | {
    label: string
    round: number
    names: string[]
    count: number
    player: string | null
    total: number
  }
}
export function notePosition(index: number, total: number) {
  return index === total ? '終局' : index === 0 ? '配札直後' : index + 1 + '手目の前'
}

export function lineText(line: Action[]) {
  return line
    .map((a) => (a.type === 'give' ? '渡す ' : a.type === 'discard' ? '捨てる ' : '') + notation(a))
    .join(' → ')
}

export function writeNote(
  note: Note,
  state: NoteState | 'delete',
  memo = note.memo,
  edit?: { line: Action[] } | { removeLine: number },
) {
  const { id, index, at } = note
  return call('stats.note', { id, index, state, memo, previous: at, ...edit })
}
