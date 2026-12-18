import type { Candidate, MoveRecord } from '../rules/types'

export interface Decision {
  index: number
  comment: string
  mistake: boolean
  options: number
  finishing: boolean
  suggestion: Candidate | null
}

export type Annotation = Pick<Decision, 'comment' | 'mistake'>

// Share both completed and in-flight batches between the log and the
// explicit review. A new knowledge level gets its own reader.
export function decisionReader(fetch: (indices: number[]) => Promise<Decision[]>) {
  const known = new Map<number, Promise<Decision>>()
  return (indices: number[]) => {
    const group = indices.filter((i) => !known.has(i))
    if (group.length) {
      const batch = fetch(group).then((rows) => {
        if (rows.length !== group.length || rows.some((row, i) => row.index !== group[i]))
          throw new Error('手順が一致しません。対局を開き直してください。')
        return rows
      })
      group.forEach((index, offset) => {
        known.set(
          index,
          batch.then((rows) => rows[offset]),
        )
      })
      void batch.catch(() => group.forEach((i) => known.delete(i)))
    }
    return Promise.all(indices.map((i) => known.get(i)!))
  }
}

export const knowledge = [
  '',
  '単独の札と短い定番の手から探します。',
  '2枚出しの選択肢を増やし、よく見る3桁の数も探します。',
  '絵札を含む3枚・4枚の組み合わせも探します。',
  '長い数を交え、次の手で使う札も考慮します。',
  '覚えた長い数や合成数出しを使って、上がりまでの手順も探します。',
]

export function decisionChange(history: number[][], move: MoveRecord, index: number) {
  const before = history[index]?.[move.seat]
  const after = history[index + 1]?.[move.seat]
  if (before == null || after == null) return undefined
  const d = Math.round((after - before) * 10) / 10
  return (d > 0 ? '+' : '') + d.toFixed(1)
}

export function needsReview(d: Decision, move: MoveRecord) {
  return d.mistake || move.penalty || move.action.type === 'timeout'
}

export function labelForDecision(d: Decision, move: MoveRecord) {
  if (move.disqualified) return '失格'
  if (move.out) return '上がり'
  if (d.finishing && d.mistake) return '上がれる候補'
  if (move.action.type === 'timeout') return '時間切れ'
  if (move.penalty) return '誤宣言'
  if (d.mistake) return '別の候補'
  if (move.action.type === 'pass') return 'パス'
  if (move.action.type === 'draw') return 'ドロー'
  return d.options ? '候補あり' : '候補なし'
}
