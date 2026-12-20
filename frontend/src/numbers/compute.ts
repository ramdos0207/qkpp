/** Keep arithmetic data in decimal strings even when a value currently fits. */
export interface Info {
  number: string
  prime: boolean
  probable: boolean
  index: number | null
  tags: string[]
  recipes: string[]
  total: number
}
export interface LongInfo extends Omit<Info, 'total'> {
  total: string
}
export interface NumberResult extends Info {
  factors: string[] | null
  previous: string | null
  next: string | null
}
export interface Permutation {
  hasMore: boolean
  total: number | null
  primes: { number: string; cards: string; probable: boolean }[]
  reason: 'multipleOf2Or5' | 'multipleOf3' | null
  partial: boolean
}
export interface Wildcards {
  matches: { number: string; values: number[] }[]
}
export interface Verification {
  valid: boolean
  number: string
  product: string
  invalid: string[]
  parts: { base: string; exponent: number }[]
}
export type Request = {
  op: 'number' | 'info' | 'check' | 'hand' | 'handRange' | 'prime' | 'permutation'
  input: string
  offset?: number
  count?: number
}

// A calculator owns its worker, so a long search can be cancelled without
// interrupting a verdict or work on another screen.
export class Calculator {
  private serial = 0
  private worker?: Worker
  private pending = new Map<
    number,
    { resolve: (value: any) => void; reject: (error: Error) => void }
  >()

  cancel() {
    if (this.pending.size) this.close()
  }

  close() {
    this.worker?.terminate()
    this.worker = undefined
    for (const item of this.pending.values())
      item.reject(new Error('端末の計算が中断されました。再度お試しください。'))
    this.pending.clear()
  }

  async run<T>(
    request:
      Request | { op: 'book' | 'factors' | 'permutationCount'; input: string; offset?: string },
    timeoutMs = 20000,
  ): Promise<T> {
    if (!this.worker) {
      const worker = new Worker(new URL('./math.worker.ts', import.meta.url), { type: 'module' })
      this.worker = worker
      worker.onerror = () => {
        if (worker === this.worker) this.close()
      }
      worker.onmessage = ({ data: { id, data, error } }) => {
        const task = this.pending.get(id)
        if (!task) return
        this.pending.delete(id)
        if (error) task.reject(new Error(error))
        else task.resolve(data)
      }
    }
    const instance = this.worker
    const id = ++this.serial
    const timeout = setTimeout(() => this.close(), timeoutMs)
    try {
      return await new Promise<T>((resolve, reject) => {
        this.pending.set(id, { resolve, reject })
        instance.postMessage({ id, request })
      })
    } finally {
      clearTimeout(timeout)
      this.pending.delete(id)
    }
  }
}

const shared = new Calculator()

export function compute<T = NumberResult>(request: Request): Promise<T> {
  return shared.run<T>(request)
}

// Only the local Wasm worker accepts 65–512 digit book entries. A page
// change needs the requested rows alone, not a new primality test.
export function longInfo(input: string) {
  return shared.run<LongInfo>({ op: 'book', input })
}

export function longRecipes(input: string, offset: bigint) {
  return shared.run<Pick<LongInfo, 'recipes'>>({ op: 'book', input, offset: offset.toString() })
}
