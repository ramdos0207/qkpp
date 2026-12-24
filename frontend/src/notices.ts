import { derived } from 'svelte/store'
import { identityVersion, me } from './app'
import { isUnknownLesson } from './destinations'
import { query, type Result } from './query'

export type Notice = {
  id: string
  kind: string
  message: string
  path: string
  at: number
  read: boolean
}

export const notices = derived(
  identityVersion,
  (_, set) =>
    query<Notice[]>('notices.list').subscribe((result) =>
      set({ ...result, data: result.data?.filter((n) => !isUnknownLesson(n.path)) }),
    ),
  {} as Result<Notice[]>,
)

// The server count may include links to retired lessons.
const total = derived(me, (user) => user.unread)
export const unread = derived(
  total,
  (count, set) => {
    if (!count) return set(0)
    return notices.subscribe(({ data }) => set(data?.filter((n) => !n.read).length ?? 0))
  },
  0,
)
