// Keep the return point in this tab's memory. Only the confirmed position
// and moves go to the editor. The hash never includes names or score text.
import { get } from 'svelte/store'
import { identityVersion, me } from '../app'
import type { HandInput, ScorePreset } from './sheet'
import type { Recreated } from './sheet-replay'

export type ReplaySelection = {
  hands: HandInput[]
  deck: string
  rule: ScorePreset
  expanded: boolean
  checked: Recreated
}
export type SheetSelection = {
  who: number
  kind: number
  cursor: number
  replay: ReplaySelection
}
type Source = { owner: string; path: string; text: string }
type ReturnPoint = Source & { names: string; selection: SheetSelection }
const owner = () => get(identityVersion) + '/' + get(me).id
let point: ReturnPoint | undefined
let table: (Source & { record?: string }) | undefined

export function leaveSheet(path: string, text: string, names: string[], selection: SheetSelection) {
  point = path
    ? {
        owner: owner(),
        path,
        text,
        names: JSON.stringify(names),
        selection: structuredClone(selection),
      }
    : undefined
}
export function sheetPath() {
  return point && point.owner === owner() ? point.path : ''
}
export function selectionAt(path: string, text: string, names: string[]) {
  if (
    !point ||
    point.owner !== owner() ||
    point.path !== path ||
    point.text !== text ||
    point.names !== JSON.stringify(names)
  )
    return
  return point.selection
}
export function returnToSheet(path: string, text: string, names: string[]) {
  const selection = selectionAt(path, text, names)
  if (selection) point = undefined
  return selection
}

export function leaveTable(path: string, text: string) {
  table = { owner: owner(), path, text }
}
export function attachRecord(text: string, record: string) {
  if (table && table.owner === owner() && table.text === text) table.record = record
}
export function tablePath(text: string, record?: string) {
  return table && table.owner === owner() && table.text === text && table.record === record
    ? table.path
    : ''
}
