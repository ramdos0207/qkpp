import { readable } from 'svelte/store'
import { call, online, revision, toast } from './app'

export type Result<T> = { data?: T; error?: string }
export function query<T = any>(op: string, params: object = {}) {
  return readable<Result<T>>({}, (set) => {
    let serial = 0
    let started = false
    let current: Result<T> = {}
    async function reload() {
      if (!started) return
      const token = ++serial
      try {
        const data = await call<T>(op, params)
        if (token === serial) set((current = { data }))
      } catch (e) {
        if (token === serial) set((current = { data: current.data, error: (e as Error).message }))
      }
    }
    const connection = online.subscribe((status) => {
      started = status
    })
    const change = revision.subscribe(reload)
    return () => {
      serial++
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
