// 出し札に制約がないので、手札を一度に出し切る。
import { addCandidate, cardId, hand } from "./sdk"

export function generate(level: i32, seed: i32): void {
  const cards = new Array<i32>()
  for (let i = 0; i < hand(); i++) cards.push(cardId(i))
  addCandidate('{"id":"play","cards":{"cards":[' + cards.join(",") + ']}}')
}

export function choose(level: i32, seed: i32): i32 {
  return 0
}
