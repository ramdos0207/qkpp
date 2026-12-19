import { derived } from 'svelte/store'
import { identityVersion, me } from './app'
import { features, noticeEnabled } from './features'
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
      set({ ...result, data: result.data?.filter((n) => noticeEnabled(n.kind, n.path)) }),
    ),
  {} as Result<Notice[]>,
)

// The server count includes notices for features absent from this build.
const total = derived(me, (user) => user.unread)
export const unread = derived(
  total,
  (count, set) => {
    if (!count || Object.values(features).every(Boolean)) return set(count)
    return notices.subscribe(({ data }) => set(data?.filter((n) => !n.read).length ?? 0))
  },
  0,
)
