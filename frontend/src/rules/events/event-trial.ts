import { call } from '../../app'
import { TrialSession } from '../trial-session'
import { placedFiles } from './catalog.js'
import type { Project } from './types'

export async function buildProject(project: Project | { bot: string }) {
  const { buildId } = await call<{ buildId: string }>('rules.build', {
    project: 'toml' in project ? placedFiles(project) : project,
  })
  return buildId
}

export class EventTrial extends TrialSession {
  async start<T>(
    project: Project,
    referenceSource: string | undefined,
    options: object,
    publishedId?: string,
    current?: { source: string; buildId: string },
  ) {
    const buildId = publishedId ?? (await buildProject(project))
    let reference: string | undefined
    if (referenceSource !== undefined && !this.lost) {
      try {
        reference = await buildProject({ bot: referenceSource })
      } catch (e) {
        throw Error('比較用botの戦略を確認してください。\n' + (e as Error).message)
      }
    }
    const botBuildId = current?.source.trim()
      ? current.buildId || (await buildProject({ bot: current.source }))
      : undefined
    const opening = await this.ask<T>('events.start', { buildId, botBuildId, ...options })
    if (reference) await this.ask('events.reference', { buildId: reference })
    return opening
  }
}
