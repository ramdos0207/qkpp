// 合成数大富豪。左辺と右辺の札をまとめて、最後まで使い切れる組を探す。
import {
  startBook, remember, width, shortlist, matchUsed, matchCount, matchTotal, cover,
  matchWidth, matchValue, matchEquation, matches, prioritize, addBookCandidates,
  addCandidate, addFormCandidates, formOptions, compareTrials, param, enabled, display,
  count, kind, plan, hand, used, sample, foul, exhausted, delay, size, leftoverMask, hasPlayRule
} from "./sdk"

let prepared = false
let ready = false
let improves = false
let completes = false
let practice = 0
let gentle = false
let closing = false
const products = new Array<string>()

// 積の各行は「覚えるlevel 式…」。同点の候補の順を保ち、remember の上限までまとめる。
function prepareProducts(): void {
  const rows = productBook.split("\n")
  const batch = new Array<string>()
  let length = 0
  for (let i = 0; i < rows.length; i++) {
    const row = rows[i]
    if (I32.parseInt(row.charAt(0)) > practice) continue
    const formulas = row.slice(2)
    if (length + formulas.length > 2048) {
      products.push(batch.join(" "))
      batch.length = 0
      length = 0
    }
    batch.push(formulas)
    length += formulas.length + 1
  }
  if (length) products.push(batch.join(" "))
}

function recall(level: i32): i32 {
  rememberEquations(level == 1 ? practice : level)
  for (let i = 0; i < products.length; i++) remember(products[i], true)
  return matches()
}

// 2組目と札が重複しないか、残りも1組で出せるかを確かめる。
function continuation(i: i32, left: i32, n: i32, level: i32): i32 {
  if (cover(i) == 1) return 4000
  let best = 0
  if (level >= 3 && left >= 3) {
    const limit = min(n, level == 3 ? 12 : level == 4 ? 32 : 64)
    for (let j = 0; j < limit; j++) {
      const rest = left - matchUsed(j)
      if (rest < 0) continue
      const end = cover(i, j)
      if (end == 1) return 2600
      if (end == 0 && rest >= 3) best = max(best, matchUsed(j) * 35)
    }
  }
  return best
}

export function generate(level: i32, seed: i32): void {
  prepared = param("base") == "10" && param("kind") == "" && hasPlayRule("factors")
  if (!prepared) {
    formOptions(false, true)
    addFormCandidates()
  } else {
    if (enabled("draw")) addCandidate('{"id":"draw"}')
    if (enabled("pass")) addCandidate('{"id":"pass"}')
  }
  // 手が進まない局では、入門・初級も短い積を少しずつ計算して候補を広げる。
  const turns = size("/log")
  practice = max(level, turns > 40 ? 3 : turns > 16 ? 2 : 1)
  gentle = gentlePlay(level, 16)
  closing = level >= 3 || (level == 1 && !gentle)
  if (prepared) prepareProducts()
  let preview = 0
  if (prepared && closing && enabled("draw") && startBook(true)) {
    preview = recall(level)
    completes = shortlist(32, width()) > 0
  }
  startBook()
  const available = recall(level)
  ready = (level == 1 || level >= 3) && cover(-1) == 1
  if (prepared && gentle) {
    offerGentlePlay(display("number"), shown("revolution"))
    return
  }
  improves = preview > available
  const n = shortlist(128, level == 1 ? width() : 0)
  for (let i = 0; i < n; i++) {
    if (width() && matchWidth(i) != width()) continue
    const take = matchUsed(i)
    const left = hand() - take
    const next = left ? continuation(i, left, n, level) : 10000
    const cut = !matchEquation(i) && (matchValue(i) == "57" || matchValue(i) == "X")
    // T・Q、次いで4・6・8を先に式に入れる。
    let score = next + take * 15 + matchTotal(i, 0x1400) * 200 + matchTotal(i, 0x150) * 100
    if (next >= 2600) {
      if (cut) score += 600
    } else {
      // Xと2は別の式に使いやすい。単独で出せない1〜2枚を残さない。
      const wildCost = leftoverMask(i) & (1 << 14) ? 90 : 330 + max(3, level) * 50
      score -= matchCount(i, 14) * wildCost + matchCount(i, 2) * (max(3, level) * 25)
      if (left <= 2) score -= 780
      if (left >= 3 && left <= 5) score -= 180
      if (matchCount(i, 14) && !matchEquation(i)) score -= 280
    }
    prioritize(i, score)
  }
  addBookCandidates(32)
}

export function choose(level: i32, seed: i32): i32 {
  if (!prepared) return compareTrials(level, seed, true)
  let draw = -1, pass = -1, best = -1
  for (let i = 0; i < count(); i++) {
    if (kind(i) == 2) { draw = i; continue }
    if (kind(i) == 3) { pass = i; continue }
    const score = sample(i, 0)
    if (score == exhausted) break
    if (score <= foul) continue
    best = i
    break
  }
  const score = best < 0 ? -1 : plan(best)
  const stock = size("/deck") > 0 || (size("/discard") > 0 && param("refill") != "none")
  // 小さな式を出すたびに端数が残り、山札を何周もする局がある。
  // 長期戦で上がりまで組めないときだけ、1枚ずつ補って最大11枚で組み直す。
  const regroup = level == 1 && size("/log") > 100 && hand() < 11 && stock
  if (regroup && score < 2600 && (draw >= 0 || (pass >= 0 && shown("drawn"))))
    best = draw >= 0 ? draw : pass
  else if (score < 10000 && completes && draw >= 0) best = draw
  // 入門は序盤に出せる手を見送らない。
  else if (score < 2600 && (!gentle || best < 0)) {
    if (width() && ready && pass >= 0) best = pass
    else if (draw >= 0 && (score < 0 || improves || (closing && hand() <= 8))) best = draw
    else if (score < 0 && hand() < 11 && pass >= 0 && stock) best = pass
  }
  if (best < 0) best = draw >= 0 ? draw : pass
  delay(540 + (seed & 255) + (best < 0 ? 0 : used(best) * 140) +
    (score >= 2600 ? 310 : 0) + (practice > level && best >= 0 && kind(best) == 1 ? 420 : 0))
  return best
}
