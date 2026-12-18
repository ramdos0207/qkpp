// 公式の自動選択。卓の種類による判断はこの戦略に集める。
import {
  count, hand, width, kind, used, digits, digit, plan, replies, guess, equation, delay,
  rank, cardId, display, size, value, preset, formOptions, addFormCandidates, addReviewCandidates,
  startBook, loadBook, bookBound, shortlist, matchTotal, matchWidth, matchUsed, matchEquation, matchCount,
  matchValue, leftoverMask, prioritize, cover, substitute, repeatPattern, addBookCandidates,
  sampleCounts, sampledCount, addRandomPlay, dropLast, setReplies, candidateValue,
  candidateWidth, markGuess, addCandidate, compareTrials
} from "./sdk"

function usesNumbers(game: string): bool {
  return game == "standard" || game == "beginner"
}

export function generate(level: i32, seed: i32): void {
  const game = preset()
  prepared = true
  if (preset(true) == "composite") {
    // 合成数出しと特殊役を候補にし、進数や場の制約は試行で確かめる。
    startBook()
    loadBook("composite", level)
    const n = shortlist(128, width())
    for (let i = 0; i < n; i++) prioritize(i, matchUsed(i))
    addBookCandidates(32)
    if (game == "configured") addFormCandidates()
    else {
      if (enabled("draw")) addCandidate('{"id":"draw"}')
      if (enabled("pass")) addCandidate('{"id":"pass"}')
    }
    return
  }
  if (!usesNumbers(game)) {
    formOptions(preset(true) == "classic", game != "")
    addFormCandidates()
    if (game == "semiprime" && hand() <= 16) addReviewCandidates(6)
    return
  }
  prepareNumbers(level, game)
}

export function choose(level: i32, seed: i32): i32 {
  const game = preset()
  // 局後検討では与えられた手だけを比較する。
  if (!prepared) {
    formOptions(preset(true) == "classic", game != "")
    estimateReplies(level)
  }
  if (!usesNumbers(game)) return compareTrials(level, seed, game != "")
  return selectNumber(level, seed)
}
let state: u32
function random(n: i32): i32 {
  state = state * 1664525 + 1013904223
  return i32((state >> 8) % u32(n))
}

// 未暗記の並びには末尾、桁和、1001・2001チェックと小さな試し割りだけを使う。
// 長い宣言を整数に変換せず、各桁から余りを求める。
function passes(i: i32, level: i32): bool {
  const n = digits(i)
  const last = digit(i, n - 1)
  if (last % 2 == 0 || last == 5) return false
  let a = 0, b = 0, c = 0
  for (let j = 0; j < n; j++) {
    const d = digit(i, j)
    a = (a * 10 + d) % 1001
    b = (b * 10 + d) % 2001
    c = (c * 10 + d) % (17 * 19)
  }
  if (b % 3 == 0) return false
  if (level < 3 && random(40) == 0) return true
  if (a % 7 == 0 || a % 11 == 0 || a % 13 == 0) return false
  if (level >= 4 && (c % 17 == 0 || c % 19 == 0)) return false
  return level < 5 || b % 23 != 0
}

function novice(i: i32): i32 {
  return used(i) * 80 + random(110)
}
function learner(i: i32): i32 {
  return used(i) * 60 + plan(i) / 4 + random(50)
}
function gold(i: i32): i32 {
  return plan(i) + (100 - replies(i)) * 2
}
function expert(i: i32): i32 {
  const risk = replies(i)
  return plan(i) + (100 - risk) * 3 + (risk == 0 && used(i) >= 2 ? 130 : 0)
}
function master(i: i32): i32 {
  const risk = replies(i)
  const endgame = hand() - used(i) <= 4
  return plan(i) + (100 - risk) * (endgame ? 6 : 3) + (risk == 0 ? 180 : 0)
}

function selectNumber(level: i32, seed: i32): i32 {
  state = u32(seed)
  let best = -1, high = -1_000_000, draw = -1, pass = -1, attempt = -1, refill = -1
  for (let i = 0; i < count(); i++) {
    if (kind(i) == 2) { draw = i; continue }
    if (kind(i) == 3) { pass = i; continue }
    if (kind(i) != 1) continue
    if (guess(i)) {
      if (plan(i) == -1) { refill = i; continue }
      if (attempt < 0 && passes(i, level)) attempt = i
      continue
    }
    const score = used(i) == hand() ? 100000 + plan(i)
      : level == 1 ? novice(i)
      : level == 2 ? learner(i)
      : level == 3 ? gold(i)
      : level == 4 ? expert(i)
      : master(i)
    if (score > high) { high = score; best = i }
  }
  // 覚えている上がりや組み切りを優先。返せない場、または多枚数の全出しで挑戦する。
  if (attempt >= 0 && high < 100000) {
    if (level < 3 && (random(32) == 0 || best < 0 && width() == 0 && hand() >= 3)) best = attempt
    if (level >= 3 && best < 0 && (width() > 0 || draw < 0 || hand() >= 5)) best = attempt
    if (level >= 4 && width() == 0 && hand() >= 7 && high < (level == 5 ? 950 : 650)
        && random(4) < level - 2) best = attempt
  }
  if (level == 5 && refill >= 0 && high < 830) best = refill
  // 公開済みの山札の先頭を使えば上がれるとき。
  if (level >= 3 && draw >= 0 && plan(draw) >= 100000 && high < 100000) best = draw
  if (best < 0) best = draw >= 0 ? draw : pass
  if (best >= 0) {
    const extra = guess(best) ? 850 : equation(best) ? 480 : 0
    delay(550 + min(18, digits(best)) * 125 + extra + random(300))
  }
  return best
}

let prepared = false
let reversed = false
let before = ""
let opponents = new Array<i32>()
let maxHand = 0
let danger = false
let stock = false

function shown(id: string): bool {
  for (let i = 0; i < size("/displays"); i++) {
    if (value("/displays/" + i.toString() + "/id") == id) return true
  }
  return false
}

function enabled(id: string): bool {
  for (let i = 0; i < size("/actions"); i++) {
    const path = "/actions/" + i.toString()
    if (value(path + "/id") == id && value(path + "/enabled") == "true") return true
  }
  return false
}

function inspect(): void {
  reversed = shown("revolution")
  before = display("number")
  stock = size("/deck") + size("/discard") > 0
  const me = value("/turn")
  const seats = size("/players")
  for (let i = 0; i < seats; i++) {
    const id = i.toString()
    if (me == id) continue
    const n = size("/hands/" + id)
    if (n > 0 && n <= 4) danger = true
    if (value("/players/" + id + "/active") == "true") {
      opponents.push(i)
      maxHand = max(maxHand, n)
    }
  }
}

// 十進の桁列は整数に収まらないことがある。
function greater(a: string, b: string): bool {
  return a.length == b.length ? a > b : a.length > b.length
}
function beats(n: string): bool {
  if (!width() || n == "X") return true
  if (before == "X" || before == n) return false
  return greater(n, before) != reversed
}

// ランク r はビット r に対応する。
const FACES = 0x7c00 // T J Q K X
const EVEN = 0x1554 // 2 4 6 8 T Q
const SINGLE = 0x68ac // 2 3 5 7 J K X
const LAST = 0x6a8a // A 3 7 9 J K X
const strong = ["", "", "1213", "131311", "13111211", "1313121011", "131313121211"]
function high(n: string, w: i32): bool {
  return w >= 2 && w <= 6 && !greater(strong[w], n)
}

function recall(level: i32): void {
  loadBook("basic", level)
  if (level >= 4) {
    repeatPattern("57")
  }
  // 返しでも残り札の組み切りでは絵札の置き換えを使える。
  if (level == 5 && (!width() || (hand() <= 10 && width() < 6))) {
    substitute("K=A3", 5)
    substitute("Q=A2", 5)
    substitute("J=AA", 5)
  }
  if (width()) bookBound(before, reversed)
  loadBook("prime", level)
}

// 同じ枚数で返せる大きい組を残し、場を取った後の上がりまで探す。
class Trump {
  constructor(public index: i32, public number: string) {}
}
function scoreBook(level: i32, draw: bool): i32 {
  const total = startBook(draw)
  if (!total) return 0
  recall(level)
  const current = width()
  const cycles = level >= 4 ? 4 : 0
  const groups = new Array<Array<Trump>>()
  for (let g = 0; g <= 10; g++) groups.push(new Array<Trump>())
  const count = shortlist(1200, current)
  let faces = 0
  for (let j = 0; j < hand(); j++) if (rank(j) >= 10) faces++
  const unknown = max(0, 18 * ((size("/players") + 3) / 4) - faces)
  if (!draw && !current && level >= 3 && !reversed) {
    for (let j = 0; j < count; j++) {
      const w = matchWidth(j)
      if (w < 2 || w > 10) continue
      const n = matchValue(j)
      if (n.length != 2 * w) continue
      const row = groups[w]
      let p = 0
      while (p < row.length && !greater(n, row[p].number)) p++
      if (p >= 24) continue
      const trump = new Trump(j, n)
      row.push(trump)
      for (let k = row.length - 1; k > p; k--) row[k] = row[k-1]
      row[p] = trump
      if (row.length > 24) row.pop()
    }
  }
  let best = -1000000
  for (let i = 0; i < count; i++) {
    const w = matchWidth(i)
    if (current && w != current) continue
    const formula = matchEquation(i)
    if (level == 1 && w > 2 && (w != 4 || formula)) continue
    const n = matchValue(i)
    if (!beats(n)) continue
    const use = matchUsed(i)
    const left = total - use
    if (draw && left != 0) continue
    const cut = !formula && (n == "57" || n == "X")
    const flip = !formula && n == "1729"
    const reverse = reversed != flip
    const strong = !reverse && high(n, w)
    const block = w > 1 && w > maxHand + i32(stock || formula)
    const free = leftoverMask(i)
    const face = matchTotal(i, FACES)
    const even = matchTotal(i, EVEN)
    let score = use * 90 + even * 13 - face * 24 - matchCount(i,14) * 70
    if (cut) score += 240
    if (strong) score += 45
    if (block) score += 180
    if (!left) score += 100000
    if (left == 1) score += (free & SINGLE) != 0 ? 60 : -190
    if (left && total >= 3 && total <= 54) {
      if (left >= 2 && !(free & LAST)) score -= 165
      const strength = reverse ? max(0, w*2 - n.length) : max(0, n.length-w)
      const guaranteed = !reverse && level == 5 && strength > unknown
      if (level >= 2 && danger) score += strength * 45
      if (level >= 4 && current) {
        score += strength * (level == 5 ? 33 : 21)
        if (strong && left <= 7) score += 205
      }
      if (guaranteed) score += 450
      if ((!current || (total <= 10 && level >= 2)) && cover(i, -1, cycles) == 1) {
        score += level == 1 ? 90 : 235
        if (cut || block || strong || guaranteed) score += 1200
        else if (level >= 2) score += strength * 50
      }
      if (!cut && !block && !reverse && w <= 10) {
        let bonus = 0
        const row = groups[w]
        for (let j = 0; j < row.length; j++) {
          const trump = row[j]
          if (!greater(trump.number, n)) break
          const tail = cover(i, trump.index, cycles)
          if (tail == -1) continue
          const top = high(trump.number, w) || w > unknown
          const dual = w >= 3 && n.length == w * 2
          const gain = tail == 1 ? (top ? 1050 : 505) + (dual ? 160 : 0) : top ? 190 : 65
          bonus = max(bonus, gain)
        }
        score += bonus
      }
    }
    best = max(best, score)
    if (!draw) prioritize(i, score)
  }
  if (!draw) addBookCandidates(160)
  return best < -500000 ? 0 : best
}

// 相手の手札と次の1枚に絵札・Xが何枚あるかを仮の配札から数える。
function estimateReplies(level: i32): void {
  if (!prepared) inspect()
  const trials = max(0, level-2) * 8
  if (!trials || !opponents.length) return
  const n = opponents.length
  const lengths = new StaticArray<i32>(n)
  for (let i = 0; i < n; i++) {
    lengths[i] = size("/hands/" + opponents[i].toString()) + i32(stock)
  }
  const sample = new StaticArray<i32>(trials*n)
  for (let t = 0; t < trials; t++) {
    sampleCounts(FACES, true)
    for (let j = 0; j < n; j++) sample[t*n+j] = sampledCount(opponents[j])
  }
  for (let i = 0; i < count(); i++) {
    if (kind(i) != 1) continue
    const number = candidateValue(i)
    if (!equation(i) && (number == "57" || number == "X")) continue
    const w = candidateWidth(i)
    const reverse = reversed != (!equation(i) && number == "1729")
    let hits = 0
    for (let t = 0; t < trials; t++) {
      for (let j = 0; j < n; j++) {
        const length = lengths[j]
        if (length < w) continue
        const faces = sample[t*n+j]
        if (reverse ? w + max(0, w - length + faces) <= number.length
                    : w + min(w, faces) >= number.length) {
          hits++
          break
        }
      }
    }
    setReplies(i, hits * 100 / trials)
  }
}

// 序盤に弱い手札を補充するためのカマトト。通常の合成数出しとして判定させる。
function replenish(game: string): void {
  const w = width()
  if (game == "beginner" || w < 3 || w > 4 || before.length >= 2*w ||
      !shown("drawn") || hand() != 12 || reversed || opponents.length != 1 ||
      maxHand < 6 || size("/deck") + size("/discard") < 12) return
  const me = value("/turn")
  for (let i = 0; i < size("/log"); i++) {
    const row = "/log/" + i.toString()
    if (value(row + "/seat") == me && !value(row + "/text").startsWith("D(")) return
  }
  const main = new Array<string>(), rest = new Array<string>(), xs = new Array<string>()
  let faces = 0, digits = "", number = ""
  for (let r = 14; r >= 1; r--) {
    for (let j = 0; j < hand(); j++) {
      if (rank(j) != r) continue
      const id = cardId(j).toString()
      if (r >= 10 && ++faces > 3) return
      if (r == 14) xs.push('"' + id + '":13')
      digits += min(13, r).toString()
      if (main.length < w) {
        main.push(id)
        number = digits
      } else rest.push(id)
    }
  }
  if (!beats(number)) return
  const index = addCandidate('{"id":"play","cards":{"cards":[' + main.join(",") +
    '],"factors.0.base":[' + rest.join(",") + '],"factors.0.exponent":[]},"rows":{"factors":1},"declarations":{' +
    xs.join(",") + '}}', -1)
  markGuess(index, digits)
}

function prepareNumbers(level: i32, game: string): void {
  inspect()
  if (enabled("draw")) {
    let after = 0
    if (level >= 3 && stock) after = scoreBook(level, true)
    addCandidate('{"id":"draw"}', after)
  }
  if (enabled("pass")) addCandidate('{"id":"pass"}')
  const best = scoreBook(level, false)
  estimateReplies(level)
  if (level == 5 && best < 830) replenish(game)
  const w = width() || (level < 4 ? min(hand(), 3) : hand())
  if (w < 3 || w > 18 || w > hand()) return
  // 未暗記の数をルールの正解判定にはかけない。
  for (let i = 0; i < 32; i++) {
    const j = addRandomPlay(w)
    if (!beats(candidateValue(j))) dropLast()
  }
}
