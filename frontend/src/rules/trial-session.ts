import { get } from 'svelte/store'
import { call, ComputeBusyError, connectionId, online } from '../app'

let serial = 0
let nextRequest = 0

// Each board or independent analysis owns a separate slot on this tab's socket.
export class TrialSession {
  private readonly slot = ++serial
  private connection?: number
  private closed = false
  private busy = false

  constructor(private readonly options: { retryBusy?: boolean } = {}) {}

  get lost() {
    return this.closed || (this.connection !== undefined && this.connection !== connectionId())
  }

  close() {
    if (!this.lost && this.connection !== undefined) {
      void call('trial.close', { slot: this.slot }).catch(() => {})
    }
    this.closed = true
  }

  async ask<T = unknown>(op: string, args: object = {}): Promise<T> {
    if (this.busy) throw new Error('手を処理しています。少しお待ちください。')
    this.busy = true
    try {
      // Leave room for other traffic under the 60 messages/s limit during replay.
      const now = performance.now()
      const delay = Math.max(0, nextRequest - now)
      nextRequest = now + delay + 25
      if (delay) await new Promise((resolve) => setTimeout(resolve, delay))
      if (this.closed) throw new Error('試し対局を終了しました。')
      if (!get(online)) throw new Error('接続していません。通信が戻ってからお試しください。')
      if (op === 'start' || op === 'position' || op === 'events.start')
        this.connection = connectionId()
      const data = { slot: this.slot, command: { ...args, op } }
      for (let attempt = 0; ; attempt++) {
        if (this.lost) throw new Error('接続が切れたため、試し対局を開始し直してください。')
        try {
          const result = await call<T>('trial.run', data)
          if (this.closed) throw new Error('試し対局を終了しました。')
          return result
        } catch (error) {
          // Only a pre-execution rejection guarantees the move wasn't applied.
          if (!this.options.retryBusy || !(error instanceof ComputeBusyError) || attempt >= 3)
            throw error
          await new Promise((resolve) => setTimeout(resolve, 250 * 2 ** attempt))
        }
      }
    } finally {
      this.busy = false
    }
  }
}
