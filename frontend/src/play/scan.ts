export interface Decision {
  index: number
  comment: string
  mistake: boolean
}

export type Annotation = Pick<Decision, 'comment' | 'mistake'>

// A new knowledge level gets its own reader for the score's visible rows.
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
