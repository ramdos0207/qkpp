// 同じ数字の組と同じマークの階段。出した後の手数と切り札の価値を比べる。
import {
  formOptions, addFormCandidates, count, kind, used, hand, rank, candidateHandIndex,
  value, size, sample, foul, exhausted, delay, compareTrials, hasPlayRule, width, cardId, addCandidate
} from "./sdk"

export function generate(level: i32, seed: i32): void {
  formOptions(true, true)
  addFormCandidates()
  if (width() > 1 || !hasPlayRule("classic")) return
  // 親のフォーム候補が組や階段で埋まっても、弱い単札を出せるようにする。
  if (level == 1 && !width() && hand() <= 128) {
    inspect()
    let weakest = -1, low = 100
    for (let j = 0; j < hand(); j++) {
      const score = ranks[j] == 8 ? 14 : strength(ranks[j])
      if (score < low) { weakest = j; low = score }
    }
    if (weakest >= 0)
      addCandidate('{"id":"play","cards":{"cards":[' + cardId(weakest).toString() + ']}}')
    return
  }
  // 同じランクの先頭がスペードの3なら、他の3を単独で出す手も残す。
  const path = "/hands/" + value("/turn") + "/"
  for (let j = 0; j < hand(); j++) {
    if (rank(j) != 3) continue
    if (value(path + j.toString() + "/card") != "3s") break
    for (let k = j + 1; k < hand(); k++) {
      if (rank(k) != 3 || value(path + k.toString() + "/card") == "3s") continue
      addCandidate('{"id":"play","cards":{"cards":[' + cardId(k).toString() + ']}}')
      break
    }
    break
  }
}

const suits = new StaticArray<i32>(128)
const ranks = new StaticArray<i32>(128)
const taken = new StaticArray<bool>(128)
let reversed = false
let last = false
let inspected = false

function inspect(): void {
  if (inspected) return
  inspected = true
  const me = value("/turn")
  for (let j = 0; j < size("/players"); j++) {
    const seat = j.toString()
    if (seat != me && value("/players/" + seat + "/active") == "true" &&
        size("/hands/" + seat) == 1) last = true
  }
  for (let j = 0; j < size("/displays"); j++) {
    if (value("/displays/" + j.toString() + "/id") == "revolution") reversed = true
  }
  for (let j = 0; j < hand(); j++) {
    const card = value("/hands/" + me + "/" + j.toString() + "/card")
    ranks[j] = rank(j)
    suits[j] = "shdc".indexOf(card.charAt(1)) + 1
  }
}

function strength(r: i32): i32 {
  if (r == 14) return 13
  const v = (r + 10) % 13
  return reversed ? 12 - v : v
}

function evaluate(i: i32, level: i32, cut: bool): i32 {
  const n = used(i)
  let wild = false, spade = false, high = -1, low = 13
  for (let k = 0; k < n; k++) {
    const j = candidateHandIndex(i, k)
    if (j < 0) return -10000
    taken[j] = true
    const r = ranks[j]
    if (r == 14) { wild = true; continue }
    if (r == 3 && suits[j] == 1) spade = true
    high = max(high, strength(r))
    low = min(low, strength(r))
  }
  let mask = 0, suit = 0, balance = 0, run = true, start = 13, end = -1
  const left = hand() - n
  for (let j = 0; j < hand(); j++) {
    if (taken[j]) { taken[j] = false; continue }
    const r = ranks[j]
    if (r == 14) continue
    const v = strength(r)
    balance += 6 - v
    if (mask & (1 << r) || !suits[j] || (suit && suit != suits[j])) run = false
    mask |= 1 << r
    suit = suits[j]
    start = min(start, v)
    end = max(end, v)
  }
  const close = popcnt(mask) <= 1 || (run && left >= 3 && end - start < left)
  const flip = n >= (high > low ? 5 : 4)
  // 入門は返せる最小の単札・組を優先。8切りや革命も、それしかなければ出す。
  if (level == 1) return 1000 - (cut || flip ? 500 : 0) - n * 16 - low
  let score = 320 + n * 95 - low * 7
  score -= popcnt(mask) * (12 + 10 * level)
  if (wild) score -= 110 + 48 * level
  if (spade && !cut) score -= 26 * level
  if (flip) score += min(300, max(-300, balance * level * 2))
  if (close) score += cut ? 2400 : 340
  if (last) score += cut || n > 1 ? 1150 : low * 90
  if (cut) score += 145
  return score
}

export function choose(level: i32, seed: i32): i32 {
  formOptions(true, true)
  if (hand() > 128 || !hasPlayRule("classic")) return compareTrials(level, seed, true)
  inspect()
  let best = -1, high = -100000, pass = -1, second = -1, next = -100000
  for (let i = 0; i < count(); i++) {
    if (kind(i) == 3) { pass = i; continue }
    const outcome = sample(i, 0)
    if (outcome == exhausted) break
    if (outcome <= foul) continue
    // 手番が続くときは8切りやスペードの3が成立した。
    const score = outcome == 10000 ? 10000 : evaluate(i, level, outcome > used(i) * 100)
    if (score > high) { second = best; next = high; best = i; high = score }
    else if (score > next) { second = i; next = score }
    if (high == 10000) break
  }
  // 僅差なら仮配札で次の席から返されるか試す。
  if (level >= 3 && second >= 0 && high - next < 180) {
    const a = sample(best, 1), b = sample(second, 1)
    if (a > foul && b > foul && next + b - 100 * used(second) > high + a - 100 * used(best)) best = second
  }
  if (best < 0) best = pass
  delay(510 + (seed & 255) + (best == pass ? 0 : 80 * used(best)) +
    (second >= 0 && high - next < 180 ? 340 : 0))
  return best
}
