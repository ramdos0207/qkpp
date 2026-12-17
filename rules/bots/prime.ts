import { count, hand, width, kind, used, digits, digit, plan, replies, guess, equation, delay } from "./sdk"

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

export function choose(level: i32, seed: i32): i32 {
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
