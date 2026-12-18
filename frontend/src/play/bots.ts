import { profiles } from '../../../rules/bots/catalog.json'
import { call } from '../app'
import { modified, type Settings } from '../rules/types'

export { profiles }

export interface PublishedBot {
  id: string
  name: string
  author: string
  version: number
  own: boolean
  botTarget?: string
  botLevel?: number
}

export async function publicBots() {
  const list = await call<(PublishedBot & { format: string })[]>('rules.list')
  return list.filter((item) => item.format === 'bot')
}

export function soloMode(guest: boolean, bot?: string, settings?: Settings) {
  const official = !bot || profiles.some((p) => p.id === bot)
  return !guest && official && !(settings && modified(settings)) ? 'レート戦' : '非レート'
}

export function botRequest(id: string) {
  if (id === 'auto') return { level: 3, policy: 'auto' }
  return { policy: profiles.some((p) => p.id === id) ? { official: id } : { buildId: id } }
}
