import { profiles } from '../../../rules/bots/catalog.json'
import ratings from '../../../rules/bots/ratings.json'
import { call } from '../app'
import { modified, type Settings } from '../rules/types'

export { profiles }

const botRatings: Partial<Record<string, number[]>> = ratings

export function botLabel(name: string, level: number, preset: string | null) {
  const rating = preset ? botRatings[preset]?.[level - 1] : undefined
  return rating == null ? name : `${name}（${rating}）`
}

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

export function soloLabel(guest: boolean, bot?: string, settings?: Settings) {
  const official = !bot || profiles.some((p) => p.id === bot)
  const ranked = !guest && official && !(settings && modified(settings))
  return '公開・1手60秒・' + (ranked ? 'レート戦' : '非レート')
}

export function botRequest(id: string) {
  if (id === 'auto') return { level: 3, policy: 'auto' }
  return { policy: profiles.some((p) => p.id === id) ? { official: id } : { buildId: id } }
}
