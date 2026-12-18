// 合成数大富豪。式の右辺で絵札を使い、最後の式を作るためにXを残す。
import {
  startBook, loadBook, width, shortlist, matchUsed, matchCount, matchTotal, cover,
  prioritize, addBookCandidates, addCandidate, addFormCandidates, formOptions,
  compareTrials, param, enabled, count, kind, plan, hand, sample, foul, exhausted, delay
} from "./sdk"

let prepared = false
export function generate(level: i32, seed: i32): void {
  startBook()
  loadBook("composite", level)
  if (param("base") != "10" || param("kind") != "") {
    // 進数や式なしで出せる数が変わったときは通常の入力も混ぜる。
    formOptions(false, true)
    addFormCandidates()
  } else {
    prepared = true
    loadBook("products", level)
    if (enabled("draw")) addCandidate('{"id":"draw"}')
    if (enabled("pass")) addCandidate('{"id":"pass"}')
  }
  const n = shortlist(128, width())
  for (let i = 0; i < n; i++) {
    const used = matchUsed(i)
    let score = used * 10 + matchTotal(i, 0x3c00) * 60 - matchCount(i, 14) * 140
    if (used == hand()) score += 5000
    else if (cover(i) == 1) score += 2000
    prioritize(i, score)
  }
  addBookCandidates(32)
}

export function choose(level: i32, seed: i32): i32 {
  if (!prepared) return compareTrials(level, seed, true)
  delay(540 + 80 * level)
  let draw = -1, pass = -1
  // 優先順に場の制約を確かめる。Xを使っても上がりが遠いときは補充を待つ。
  for (let i = 0; i < count(); i++) {
    if (kind(i) == 2) { draw = i; continue }
    if (kind(i) == 3) { pass = i; continue }
    const score = sample(i, 0)
    if (score == exhausted) break
    if (score <= foul) continue
    if (plan(i) > 0 || (draw < 0 && hand() > 10)) return i
    break
  }
  return draw >= 0 ? draw : pass
}
