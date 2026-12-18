// 素数大富豪。配札と罰札の設定は複製先のプリセットから読む。
import {
  count, hand, width, kind, used, digits, digit, plan, replies, guess, equation, delay,
  rank, cardId, display, size, value, enabled, param, hasPlayRule, deckCount, formOptions, addFormCandidates,
  startBook, remember, bookBound, shortlist, matchTotal, matchWidth, matchUsed, matchEquation, matchCount,
  matchValue, leftoverMask, prioritize, cover, substitute, repeatPattern, addBookCandidates,
  sampleCounts, sampledCount, sampledCanMake, addRandomPlay, dropLast, setReplies, candidateValue,
  candidateWidth, candidateHandIndex, markGuess, addCandidate, compareTrials
} from "./sdk"

let useTrials = false
let gentle = false
let expanded = false

export function generate(level: i32, seed: i32): void {
  prepared = true
  // 暗記表の前提が変わった卓では、入力欄から作った手を試して確かめる。
  useTrials = deckCount(1) > 0 || param("cutNumber") != "57" || param("revolutionNumber") != "1729" ||
    param("base") != "10" || param("kind") != "prime" ||
    !hasPlayRule("cut") || !hasPlayRule("revolution") || !hasPlayRule("factors") ||
    !hasPlayRule("joker") || !hasPlayRule("numbers") || !hasPlayRule("prime")
  if (useTrials) {
    formOptions(false, true)
    addFormCandidates()
    return
  }
  prepareNumbers(level, seed)
}

export function choose(level: i32, seed: i32): i32 {
  if (useTrials) return compareTrials(level, seed, true)
  // 局後検討では与えられた手だけを比較する。
  if (!prepared) estimateReplies(level)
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
  const avoidJoker = shown("jokerWarning")
  let best = -1, high = -1_000_000, draw = -1, pass = -1, attempt = -1, refill = -1
  for (let i = 0; i < count(); i++) {
    if (kind(i) == 2) { draw = i; continue }
    if (kind(i) == 3) { pass = i; continue }
    if (kind(i) != 1) continue
    if (avoidJoker && candidateValue(i) == "X") continue
    if (guess(i)) {
      if (plan(i) == -1) { refill = i; continue }
      if (attempt < 0 && passes(i, level)) attempt = i
      continue
    }
    const score = used(i) == hand() ? 100000 + plan(i)
      : level == 1 ? plan(i)
      : level == 2 ? learner(i)
      : level == 3 ? gold(i)
      : level == 4 ? expert(i)
      : master(i)
    if (score > high) { high = score; best = i }
  }
  // 覚えている上がりや組み切りを優先。返せない場、または多枚数の全出しで挑戦する。
  if (attempt >= 0 && high < 100000 && !keepHand) {
    if (level == 1 && best < 0 && (!width() || draw < 0)) best = attempt
    if (level == 2 && (random(32) == 0 || best < 0 && width() == 0 && hand() >= 3)) best = attempt
    if (level >= 3 && best < 0 && (width() > 0 || draw < 0 || hand() >= 5)) best = attempt
    if (level >= 4 && width() == 0 && hand() >= 7 && high < (level == 5 ? 950 : 650)
        && random(4) < (variablePenalty ? level - 2 : 1)) best = attempt
  }
  // 暗記した上がりと組み切りを優先し、未知の全出しの前に1枚引いて組み直す。
  if (prepared && level >= 4 && variablePenalty && high < 100000) {
    if (draw >= 0 && !width() && opening && hand() == 11 &&
        (best == attempt || (level == 5 && maxHand >= 20 && high < 1100))) best = draw
    if (high < 830 && (drawForRefill || refill >= 0)) best = drawForRefill ? draw : refill
  }
  // 公開済みの山札の先頭を使えば上がれるとき。
  if (level >= 3 && draw >= 0 && plan(draw) >= 100000 && high < 100000) best = draw
  if (best < 0) best = pass >= 0 && keepHand ? pass : draw >= 0 ? draw : pass
  if (best >= 0) {
    const extra = guess(best) ? 850 : equation(best) ? 480 : 0
    const thinking = count() > 40 && level >= 3 ? 360 : 0
    delay(550 + min(18, digits(best)) * 125 + extra + thinking + random(300))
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
let variablePenalty = false
let opening = true
let keepHand = false
let drawForRefill = false
let preferredWidth = 0

function inspect(): void {
  reversed = shown("revolution")
  before = display("number")
  variablePenalty = param("penalty") == "-1"
  stock = size("/deck") > 0 || (param("refill") != "none" && size("/discard") > 0)
  const me = value("/turn")
  const seats = size("/players")
  for (let i = 0; i < seats; i++) {
    const id = i.toString()
    if (me == id) continue
    const n = size("/hands/" + id)
    if (value("/players/" + id + "/active") == "true") {
      if (n > 0 && n <= 4) danger = true
      opponents.push(i)
      maxHand = max(maxHand, n)
    }
  }
  // 自分が最初に出した札の枚数を、その局で得意とする枚数にする。
  const log = size("/log")
  for (let i = 0; i < min(log, 48); i++) {
    const row = "/log/" + i.toString()
    if (value(row + "/seat") != me) continue
    const text = value(row + "/text")
    if (text.startsWith("D(")) continue
    opening = false
    if (text == "%") continue
    while (preferredWidth < text.length && "A23456789TJQKX".includes(text.charAt(preferredWidth))) preferredWidth++
    break
  }
  if (log > 48) opening = false
}

function beats(n: string): bool {
  return !width() || stronger(n, before, reversed)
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
  const depth = level == 4 && !expanded ? 3 : level
  rememberBasics(depth)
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
  // 入門でも短い定番手を使い、初級と中級は中級の表まで思い出す頻度を変える。
  if (level <= 3) rememberPrimes(expanded ? 3 : 2)
  else if (depth < level) rememberPrimes(depth)
  else rememberPrimes(level)
}

// 同じ枚数で返せる大きい組を残し、場を取った後の上がりまで探す。
class Trump {
  constructor(public index: i32, public number: string) {}
}
function scoreBook(level: i32, draw: bool): i32 {
  const total = startBook(draw)
  if (!total) return 0
  recall(level)
  if (level == 1 && width()) keepHand = cover(-1) == 1
  if (gentle) return offerGentlePlay(before, reversed)
  const current = width()
  const cycles = level >= 4 ? 4 : 0
  const groups = new Array<Array<Trump>>()
  for (let g = 0; g <= 10; g++) groups.push(new Array<Trump>())
  const count = shortlist(1200, current)
  if (!draw && current && level >= 3) keepHand = cover(-1, -1, cycles) == 1
  let faces = 0
  for (let j = 0; j < hand(); j++) if (rank(j) >= 10) faces++
  // 初心者向けでは T・Q が少なく、人数によってデッキの組数も変わる。
  const unknown = max(0, deckCount(FACES) - faces)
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
    if (!allowedWidth(level, w)) continue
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
    if (level >= 2 && w == preferredWidth && w >= 3) score += 36
    if (level <= 2) score += familiarity(n, formula) * 35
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
      const finishes = (!current || (total <= 10 && level >= 2)) && cover(i, -1, cycles) == 1
      if (finishes) {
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
          // 二刀流。返されたら切り札、流されたら残りをそのまま出せる。
          const dual = w >= 3 && finishes && tail == 1
          const gain = tail == 1 ? (top ? 1050 : 505) + (dual ? 920 : 0) : top ? 190 : 65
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

// 桁数だけでは区別できない切り札は、同じ仮配札で右辺まで確保できるかを調べる。
// 強い順に並べ、各枚数の最大値だけを残す。
function counter(seat: i32, w: i32): i32 {
  if (w == 2) {
    if (sampledCanMake(seat, "KK=TA*K") || sampledCanMake(seat, "KK=A3*TA")) return 1313
    if (sampledCanMake(seat, "KQ=2^5*4A")) return 1312
    if (sampledCanMake(seat, "KJ=3*A9*23")) return 1311
    if (sampledCanMake(seat, "KT=2*5*KA")) return 1310
  } else if (w == 3) {
    if (sampledCanMake(seat, "KKK=3*7*K^2*37")) return 131313
    if (sampledCanMake(seat, "KKQ=2^4*29*283")) return 131312
    if (sampledCanMake(seat, "KKJ")) return 131311
  } else {
    if (sampledCanMake(seat, "KKKK=K*73*TA*K7")) return 13131313
    if (sampledCanMake(seat, "KKKQ=2^4*3*273569")) return 13131312
    if (sampledCanMake(seat, "KKQK=3*379*J549")) return 13131213
    if (sampledCanMake(seat, "KKQT=2*3*5*A67*262A")) return 13131210
    if (sampledCanMake(seat, "KKJK=29*452797")) return 13131113
    if (sampledCanMake(seat, "KKJQ=2^3*A64K89") || sampledCanMake(seat, "KKJQ=2^3*A64A389")) return 13131112
    if (sampledCanMake(seat, "KQJK=683*A92J")) return 13121113
    if (sampledCanMake(seat, "KJKQ=2^4*8A9457")) return 13111312
    if (sampledCanMake(seat, "KJQJ")) return 13111211
  }
  return 0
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
  // 多人数卓では全員分の桁数を優先し、照合する式の数を制限する。
  let exact = 0
  if (level == 5 && !reversed && n <= 3) {
    for (let i = 0; i < count(); i++) {
      const w = candidateWidth(i)
      if (w >= 2 && w <= 4 && high(candidateValue(i), w)) exact |= 1 << w
    }
  }
  const tops = new StaticArray<i32>(trials * 5)
  const sample = new StaticArray<i32>(trials*n)
  for (let t = 0; t < trials; t++) {
    sampleCounts(FACES, true)
    for (let j = 0; j < n; j++) {
      const faces = sampledCount(opponents[j])
      sample[t*n+j] = faces
      for (let w = 2; w <= min(4, faces); w++) {
        if (!(exact & (1 << w))) continue
        const k = t * 5 + w
        tops[k] = max(tops[k], counter(opponents[j], w))
      }
    }
  }
  for (let i = 0; i < count(); i++) {
    if (kind(i) != 1) continue
    const number = candidateValue(i)
    if (!equation(i) && (number == "57" || number == "X")) continue
    const w = candidateWidth(i)
    const reverse = reversed != (!equation(i) && number == "1729")
    let hits = 0
    const target = w <= 4 && (exact & (1 << w)) && high(number, w) ? I32.parseInt(number) : 0
    for (let t = 0; t < trials; t++) {
      if (target > 0) {
        if (tops[t * 5 + w] > target) hits++
        continue
      }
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
function replenish(): void {
  const w = width()
  if (!variablePenalty || !opening || w < 3 || w > 4 || reversed || opponents.length != 1 ||
      maxHand < 6 || keepHand || size("/deck") + size("/discard") < 12) return
  const drawn = shown("drawn")
  if (hand() != (drawn ? 12 : 11)) return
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
  // 引く前から補充を検討する。引いた札で有力な返しができれば、そちらを優先する。
  if (!drawn) {
    drawForRefill = enabled("draw")
    return
  }
  const index = addCandidate('{"id":"play","cards":{"cards":[' + main.join(",") +
    '],"factors.0.base":[' + rest.join(",") + '],"factors.0.exponent":[]},"rows":{"factors":1},"declarations":{' +
    xs.join(",") + '}}', -1)
  markGuess(index)
}

function prepareNumbers(level: i32, seed: i32): void {
  inspect()
  // 引く前後で同じ暗記範囲を使う。罰札固定の初心者向けは配札も異なる。
  const roll = seed & 255
  const chance = variablePenalty ? [0, 0, 85, 140, 110, 256] : [0, 0, 40, 95, 45, 256]
  expanded = roll < chance[level]
  gentle = gentlePlay(level) && (variablePenalty ? 130 : 220) > roll
  if (enabled("draw")) {
    let after = 0
    if (level >= 3 && stock) after = scoreBook(level, true)
    addCandidate('{"id":"draw"}', after)
  }
  if (enabled("pass")) addCandidate('{"id":"pass"}')
  const best = scoreBook(level, false)
  if (level == 1 && best > 0) return
  estimateReplies(level)
  if (level == 5 && best < 830) replenish()
  let w = width() || (level < 4 ? min(hand(), 3) : hand())
  // 並べ替えても3の倍数なら、次に単独で出せる札を1枚残す。
  let spare = false
  if (level >= 4 && !width() && w >= 7 && w <= 18) {
    let sum = 0, wild = false
    for (let j = 0; j < w; j++) {
      sum += rank(j)
      if (rank(j) == 14) wild = true
    }
    if (!wild && sum % 3 == 0) {
      spare = true
      w--
    }
  }
  if (w < 3 || w > 18 || w > hand() || !allowedWidth(level, w)) return
  // 未暗記の数をルールの正解判定にはかけない。
  for (let i = 0; i < 32; i++) {
    const j = addRandomPlay(w)
    if (!beats(candidateValue(j))) { dropLast(); continue }
    if (spare) {
      let unused = w * (w + 1) / 2
      for (let k = 0; k < w; k++) unused -= candidateHandIndex(j, k)
      if (!(SINGLE & (1 << rank(unused)))) dropLast()
    }
  }
}
