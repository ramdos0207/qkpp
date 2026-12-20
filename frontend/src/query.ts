import { derived, readable } from 'svelte/store'
import { queueRefresh } from './play/refresh'
import { call, online, ready, revision, lobbyRevision, noticeRevision, toast } from './app'

export type Result<T> = { data?: T; error?: string }
export function query<T = any>(op: string, params: object = {}, enabled = true, delay = 0) {
  if (!enabled) return readable<Result<T>>({})
  return readable<Result<T>>({}, (set) => {
    let started = false
    let loaded = false
    const queue = queueRefresh(async () => {
      if (!started) return
      try {
        const data = await call<T>(op, params)
        if (queue.active) {
          loaded = true
          set({ data })
        }
      } catch (e) {
        // A user may have just withdrawn access to this book or profile.
        if (queue.active) {
          loaded = false
          set({ error: (e as Error).message })
        }
      }
    })
    const connection = derived([online, ready], (pair) => pair).subscribe(
      ([status, initialized]) => {
        if (initialized && !status && !loaded) set({ error: '接続が戻ると自動で読み込みます。' })
        if (status && !started && !loaded) set({})
        started = status
      },
    )
    const updates =
      op === 'notices.list' ? noticeRevision : op === 'play.lobby' ? lobbyRevision : revision
    // Let rapid search edits cancel the pending first read. Keep live updates immediate.
    let timer: number | undefined
    const change = updates.subscribe(() => {
      if (delay && !loaded) {
        timer ??= window.setTimeout(() => {
          timer = undefined
          void queue.load()
        }, delay)
      } else void queue.load()
    })
    return () => {
      clearTimeout(timer)
      queue.stop()
      connection()
      change()
    }
  })
}
export async function mutate(op: string, data: object = {}, success = '') {
  try {
    const result = await call(op, data)
    if (success) toast(success)
    return result
  } catch (e) {
    toast((e as Error).message, true)
    return null
  }
}
