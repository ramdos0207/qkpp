import { call } from '../../app'
import { BuildError } from '../../editor/diagnostics'
import { TrialSession } from '../trial-session'
import { placedFiles } from './catalog.js'
import type { Project } from './types'

export async function buildProject(project: Project | { bot: string }, reference = false) {
  const payload = 'toml' in project ? placedFiles(project) : project
  try {
    const { buildId } = await call<{ buildId: string }>('rules.build', { project: payload })
    return buildId
  } catch (e) {
    const error = new BuildError(
      (e as Error).message,
      'toml' in project ? 'rule' : reference ? 'reference' : 'bot',
    )
    if (reference) error.message = '比較用botの戦略を確認してください。\n' + error.message
    if (
      error.issues.some((issue) =>
        'toml' in project ? !Object.hasOwn(project.sources, issue.file!) : issue.file !== 'bot',
      )
    ) {
      throw Error(error.message)
    }
    throw error
  }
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
    const reference =
      referenceSource !== undefined && !this.lost
        ? await buildProject({ bot: referenceSource }, true)
        : undefined
    const botBuildId = current?.source.trim()
      ? current.buildId || (await buildProject({ bot: current.source }))
      : undefined
    const opening = await this.ask<T>('events.start', { buildId, botBuildId, ...options })
    if (reference) await this.ask('events.reference', { buildId: reference })
    return opening
  }
}
