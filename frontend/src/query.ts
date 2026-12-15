import { readable } from 'svelte/store'
import { queueRefresh } from './play/refresh'
import { call, online, revision, toast } from './app'

export type Result<T> = { data?: T; error?: string }
export function query<T = any>(op: string, params: object = {}, enabled = true) {
  if (!enabled) return readable<Result<T>>({})
  return readable<Result<T>>({}, (set) => {
    let started = false
    let current: Result<T> = {}
    const queue = queueRefresh(async () => {
      if (!started) return
      try {
        const data = await call<T>(op, params)
        if (queue.active) set((current = { data }))
      } catch (e) {
        if (queue.active) set((current = { data: current.data, error: (e as Error).message }))
      }
    })
    const connection = online.subscribe((status) => {
      started = status
    })
    const change = revision.subscribe(queue.load)
    return () => {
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
