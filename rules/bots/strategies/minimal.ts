// 入門は相手にも手番が回るように1枚ずつ、それ以外は一度に出し切る。
import { addCandidate, cardId, hand } from "./sdk"

export function generate(level: i32, seed: i32): void {
  const cards = new Array<i32>()
  const n = level == 1 ? 1 : hand()
  for (let i = 0; i < n; i++) cards.push(cardId(i))
  addCandidate('{"id":"play","cards":{"cards":[' + cards.join(",") + ']}}')
}

export function choose(level: i32, seed: i32): i32 {
  return 0
}
