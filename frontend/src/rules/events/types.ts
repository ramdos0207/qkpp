export type Form = {
  id: string
  cards: Record<string, number[]>
  rows: Record<string, number>
  values: Record<string, number>
  declarations: Record<number, number>
}
export type Field = {
  name: string
  label: string
  min?: number
  max?: number
  rows?: number
  type: string
  required?: boolean
  fields?: Field[]
  declaration?: { rank: number; min: number; max: number; required: boolean }
  options?: (number | { label: string; value: number })[]
}
export type Controls = { id: string; label: string; enabled: boolean; inputs: Field[] }
export type WinEstimates = { from: number; history: number[][]; estimate: string }
type RuleFuel = { used: number; peak: number; callback: string; warning?: string }
export type TrialFuel = {
  limit: number
  callbackLimit: number
  rule: RuleFuel
  view: RuleFuel
  bot: { used: number; limit: number; init: number; initLimit: number } | null
}
export type EventView = {
  fuel?: TrialFuel
  name: string
  names: string[]
  revision: number
  replayFrom?: number
  turn: number
  turnNumber: number
  hands: { card: string; id: number | null }[][]
  field: { seat: number | null; cards: string[]; declarations: (number | null)[] }[]
  discard: string[]
  deck: string[]
  displays: { id: string; position: string; seat: number; label: string; value: string }[]
  players: { active: boolean; place: number; left: boolean }[]
  actions: Controls[]
  ranks: number[]
  log: { seat: number; turn: number; text: string; joinNext: boolean; id?: string }[]
  undo?: boolean
  redo?: boolean
  hasBot?: boolean
  seriesFinished?: boolean
  seriesRanks?: number[] | null
}
export type Project = { toml: string; sources: Record<string, string> }

export type Revision = { id: string; version: number; summary: string }
export type PublishData = { name: string; summary: string; previous: string }
export type Publication = Revision & {
  buildId?: string
  name: string
  author: string
  own: boolean
  latest: string
  history: Revision[]
}
