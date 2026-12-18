import { call } from '../app'
import { buildProject } from '../rules/events/event-trial'
import type { Project, Publication } from '../rules/events/types'
import { presetLabel, type Settings } from '../rules/types'
import type { Config, Room } from './api'
import { settingsKey } from './ruleHistory'
import { proposalChanges } from './setup'

// Never infer which custom game is selected from Config.settings. That field
// also exists on non-standard tables, where it is just a placeholder.
export type CustomPreset =
  | { source: 'current'; name: string }
  | { source: 'draft'; name: string; project: Project }
  | { source: 'published'; name: string; id: string; author: string; version: number }
  | { source: 'template'; name: string; id: string; template: string }
export type RoomRules = { settings: Settings; custom?: CustomPreset }

export function currentRules(room: Room): RoomRules {
  return {
    settings: room.config.settings,
    custom: room.eventPreset ? { source: 'current', name: room.label } : undefined,
  }
}

export function ruleName({ custom, settings }: RoomRules) {
  if (!custom) return presetLabel(settings)
  if (custom.source === 'published') return custom.name + ' v' + custom.version
  return custom.name
}

export function compareRules(before: RoomRules, after: RoomRules) {
  if (settingsKey(before) === settingsKey(after)) return []
  if (!before.custom && !after.custom) {
    const changes = proposalChanges(before.settings, after.settings)
    return changes.length ? changes : ['札のリストやルールの設定値を変更しました。']
  }
  return ['プリセット　' + ruleName(before) + ' → ' + ruleName(after)]
}

// Resolve the exact version chosen in the picker. Keep sources local for
// subsequent editing. Only the server's build or template ID goes to play.config.
export async function resolvePreset(custom: CustomPreset | undefined) {
  if (!custom) return { data: {}, project: undefined }
  if (custom.source === 'current') return { data: { keepPreset: true }, project: undefined }
  if (custom.source === 'template') return { data: { ruleTemplate: custom.id }, project: undefined }
  if (custom.source === 'published') {
    const { buildId, project } = await call<Publication & { project: Project }>('rules.get', {
      id: custom.id,
    })
    return { data: { buildId: buildId ?? (await buildProject(project)) }, project }
  }
  return { data: { buildId: await buildProject(custom.project) }, project: custom.project }
}

export function roomError({ capacity, access, club, clock }: Config, players: number) {
  if (capacity && capacity < players)
    return '参加者が' + players + '人います。定員を増やしてください。'
  if (access === 'club' && !club) return '公開先のクラブを選択してください。'
  if (clock.mode === 'perTurn' || clock.mode === 'fischer') {
    if (!Number.isInteger(clock.seconds) || clock.seconds < 5 || clock.seconds > 86400)
      return '持ち時間は5〜86400秒の整数で指定してください。'
    if (
      clock.mode === 'fischer' &&
      (!Number.isInteger(clock.increment) || clock.increment < 1 || clock.increment > 3600)
    )
      return '加算時間は1〜3600秒の整数で指定してください。'
  }
  return ''
}
