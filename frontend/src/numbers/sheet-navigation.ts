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
type ReturnPoint = {
  owner: string
  path: string
  text: string
  names: string
  selection: SheetSelection
}
const owner = () => get(identityVersion) + '/' + get(me).id
let point: ReturnPoint | undefined

export function leaveSheet(path: string, text: string, names: string[], selection: SheetSelection) {
  point = {
    owner: owner(),
    path,
    text,
    names: JSON.stringify(names),
    selection: structuredClone(selection),
  }
}
export function sheetPath() {
  return point && point.owner === owner() ? point.path : ''
}
export function returnToSheet(path: string, text: string, names: string[]) {
  if (
    !point ||
    point.owner !== owner() ||
    point.path !== path ||
    point.text !== text ||
    point.names !== JSON.stringify(names)
  )
    return
  const { selection } = point
  point = undefined
  return selection
}
