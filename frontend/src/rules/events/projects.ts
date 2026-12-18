import { cached, remember } from '../../app'
import type { Project } from './types'

export function localProject(account: string) {
  return cached<Project | null>('event-project.' + account, null)
}

// Only the host's last five local copies are available to reopen in the editor.
function sources(account: string) {
  return cached<{ id: string; project: Project }[]>('room-project.' + account, [])
}

export function roomProject(account: string, id: string) {
  return sources(account).find((x) => x.id === id)?.project
}

export function keepSource(account: string, id: string, project?: Project) {
  const list = sources(account).filter((x) => x.id !== id)
  if (project) list.unshift({ id, project })
  remember('room-project.' + account, list.slice(0, 5))
}
