// A disposable copy of an editor position in the existing rule engine worker.
// Only the trusted engine is instantiated by the browser. Named rules stay
// in its interpreter. No moves, cards, room IDs or account data go online.
import type { Active, Position } from '../play/api'
import type { MoveRecord, Review, View } from '../rules/types'
import { zoneName } from './position'

export type Line = {
  log: MoveRecord[]
  winRates: number[]
  hands: number[]
  winner?: number
}

export function line(review: Review): Line {
  return {
    log: review.view.log,
    winRates: review.winRates,
    hands: review.view.hands.map((h) => h.length),
    winner: review.view.rank[0],
  }
}

export function splitPoint(a: MoveRecord[], b: MoveRecord[]) {
  const count = Math.min(a.length, b.length)
  for (let i = 0; i < count; i++) {
    if (a[i].seat !== b[i].seat || JSON.stringify(a[i].action) !== JSON.stringify(b[i].action))
      return i
  }
  return count
}

export function label(move: MoveRecord) {
  const a = move.action
  if (a.type === 'draw') return move.drawn.join('') + 'を引く'
  if (a.type === 'pass') return 'パス'
  if (a.type === 'give') return a.cards?.join('') + 'を渡す'
  if (a.type === 'discard') return a.cards?.join('') + 'を捨てる'
  return move.text
}

export class PositionLab {
  private worker?: Worker
  private reject?: (e: Error) => void

  close() {
    this.worker?.terminate()
    this.worker = undefined
    this.reject?.(new Error('試し対局を終了しました。'))
  }

  async ask<T = unknown>(op: string, args: object = {}): Promise<T> {
    if (this.reject) throw new Error('手を処理しています。少しお待ちください。')
    const w = (this.worker ??= new Worker(new URL('../rules/trial.worker.ts', import.meta.url), {
      type: 'module',
    }))
    const timer = setTimeout(() => {
      this.reject?.(new Error('計算時間を超えました。局面やルールを調整してください。'))
      this.close()
    }, 15000)
    try {
      return await new Promise<T>((resolve, reject) => {
        this.reject = reject
        w.onerror = () => {
          reject(new Error('対局エンジンを読み込めません。再読み込みしてお試しください。'))
          this.close()
        }
        w.onmessage = ({ data }) =>
          data.error ? reject(new Error(data.error)) : resolve(data.data)
        w.postMessage({ op, ...args })
      })
    } finally {
      clearTimeout(timer)
      this.reject = undefined
    }
  }

  async start(start: Position) {
    await this.ask('position', { ...start, seed: 57 })
  }

  async follow(current: MoveRecord[], target: MoveRecord[], progress: (n: number) => void) {
    const first = splitPoint(current, target)
    if (first < current.length) await this.ask('seek', { index: first })
    for (let index = first; index < target.length; index++) {
      await this.ask('action', { index, action: target[index].action })
      progress(index + 1)
    }
  }
}

// Reuse the live hand controls, including joker declarations, manual order,
// custom bases and extra actions. All other room features remain unavailable.
export function activeRoom(view: View, setup: Position): Active {
  const players = setup.hands.map((_, i) => ({
    name: zoneName(i),
    uid: String(i),
    icon: '',
    handle: '',
    guest: true,
    level: 0,
    wins: 0,
    ready: true,
  }))
  return {
    id: 'local',
    host: '',
    now: 0,
    me: view.turn,
    players,
    view,
    previous: [],
    round: 1,
    phase: view.finished ? 'finished' : 'playing',
    setupRevision: 0,
    official: false,
    practice: true,
    practiceFrom: 0,
    label: '局面の検討',
    tournament: false,
    delay: 0,
    paused: false,
    rematch: null,
    config: {
      settings: setup.settings,
      capacity: players.length,
      first: setup.turn,
      access: 'private',
      club: '',
      ranked: false,
      title: '局面の検討',
      clock: { mode: 'none', seconds: 60, increment: 0 },
    },
  }
}

export function snapshot(setup: Position, current: Review): Position {
  const { view, deck } = current
  if (view.finished || view.rank.length || view.left.length || view.hands.some((h) => !h.length)) {
    throw new Error('上がった席があるため保存できません。上がる前の手に戻してください。')
  }
  return {
    settings: setup.settings,
    hands: view.hands,
    deck,
    field: view.field,
    turn: view.turn,
    revolution: view.revolution,
  }
}
