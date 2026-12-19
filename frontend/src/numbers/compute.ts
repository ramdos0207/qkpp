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
  op: 'number' | 'info' | 'check' | 'hand' | 'prime' | 'permutation'
  input: string
  offset?: number
  count?: number
}

let serial = 0
let worker: Worker | undefined
const pending = new Map<number, { resolve: (value: any) => void; reject: (error: Error) => void }>()

function reset() {
  worker?.terminate()
  worker = undefined
  for (const item of pending.values())
    item.reject(new Error('端末の計算が中断されました。再度お試しください。'))
  pending.clear()
}

function calculator() {
  if (!worker) {
    worker = new Worker(new URL('./math.worker.ts', import.meta.url), { type: 'module' })
    worker.onerror = reset
    worker.onmessage = ({ data: { id, data, error } }) => {
      const task = pending.get(id)
      if (!task) return
      pending.delete(id)
      if (error) task.reject(new Error(error))
      else task.resolve(data)
    }
  }
  return worker
}

/** Use the same Rust calculations locally in a worker or explicitly via HTTP. */
export async function compute<T = NumberResult>(request: Request, server = false): Promise<T> {
  if (server) {
    const res = await fetch('/api/math', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(request),
      signal: AbortSignal.timeout(15000),
    })
    const body = await res.json()
    if (!body.ok) throw new Error(body.error || '判定に失敗しました。入力を確認してください。')
    return body.data
  }
  return local<T>(request)
}

// Only the local Wasm worker accepts 65–512 digit book entries. A page
// change needs the requested rows alone, not a new primality test.
export function longInfo(input: string) {
  return local<LongInfo>({ op: 'book', input })
}

export function longRecipes(input: string, offset: bigint) {
  return local<Pick<LongInfo, 'recipes'>>({ op: 'book', input, offset: offset.toString() })
}

async function local<T>(request: object): Promise<T> {
  const instance = calculator()
  const id = ++serial
  const timeout = setTimeout(reset, 20000)
  try {
    return await new Promise<T>((resolve, reject) => {
      pending.set(id, { resolve, reject })
      instance.postMessage({ id, request })
    })
  } finally {
    clearTimeout(timeout)
    pending.delete(id)
  }
}
