import {
  addCandidate, afterSize, afterValue, cardId, count, delay, deckCount, display, hand, hasAction,
  localBotsOnly, plan, playCount, rank, rejected, sampleWith, size, value
} from "./sdk"

const faces = "A23456789TJQK"
const copies = new StaticArray<i32>(15)
let claim: i32 = 0
let players: i32 = 0
let pass: i32 = -1
let challenge: i32 = -1
let certain = false

function numberOf(label: string): i32 {
  return label == "10" ? 10 : faces.indexOf(label) + 1
}

export function generate(level: i32, seed: i32): void {
  if (hasAction("collect")) {
    addCandidate('{"id":"collect"}')
    return
  }
  const seats = size("/players")
  for (let i = 0; i < seats; i++) {
    if (value("/players/" + i.toString() + "/active") == "true") players++
  }
  if (hasAction("play")) {
    claim = numberOf(display("nextRank"))
    // スートだけが異なる札は同じ手。候補には数字を添える。
    for (let i = 0; i < hand(); i++) {
      const r = rank(i)
      if (copies[r]++ == 0) {
        addCandidate('{"id":"play","cards":{"cards":[' + cardId(i).toString() + ']}}', r)
      }
    }
  } else {
    claim = numberOf(display("claim"))
    pass = addCandidate('{"id":"pass"}')
    estimate(level)
    // 長期戦で推測を控える場合でも、宣言が成り立たないときは候補に残す。
    if (certain || !localBotsOnly() || playCount() < 52)
      challenge = addCandidate('{"id":"doubt"}')
  }
}

// 全員が見送った場合の自分の宣言を逆算し、終盤に必要な札を優先して残す。
function playScore(r: i32, level: i32): i32 {
  const n = hand()
  let available = copies[r]
  // 嘘をつくなら同じ数字の余分な札から使い、次の宣言の選択肢を残す。
  let score = (r == claim ? 500 : 0) + copies[r] * 10
  for (let i = n - 1; i > 0; i--) {
    if ((claim - 1 + i * players) % 13 + 1 != r) continue
    if (--available > 0) continue
    if (i == n - 1) return score - 1000
    if (level >= 2) score -= 100 / (n - i)
    break
  }
  return score
}

let author: string = ""
let remaining: i32 = 0
let bluff: i32 = 0
let strength: i32 = 0

// 宣言に合う札を持っていれば出すと仮定し、元の手札に1枚もなかった
// 確率を千分率で推定する。場の自分の札は既知、他人の伏せ札は未知。
function estimate(level: i32): void {
  const pile = size("/field")
  author = value("/field/" + (pile - 1).toString() + "/seat")
  remaining = size("/hands/" + author)
  let unseen = deckCount(0x3ffe) - hand()
  let missing = deckCount(1 << claim)
  for (let i = 0; i < hand(); i++) if (rank(i) == claim) missing--
  for (let i = 0; i < pile - 1; i++) {
    const card = value("/field/" + i.toString() + "/cards/0")
    if (card == "?") continue
    unseen--
    if (card.charAt(0) == faces.charAt(claim - 1)) missing--
  }
  certain = missing <= 0
  if (certain) return
  bluff = 1000
  for (let i = 0; i < missing && i < unseen; i++) {
    bluff = bluff * max(0, unseen - remaining - 1 - i) / (unseen - i)
  }
  if (level < 3) return
  // 直近に公開されたダウトの成否を、疑った席ではなく宣言者に結びつける。
  let result = 0, trend = 0
  const end = size("/log")
  for (let i = end - 1; i >= max(0, end - 48); i--) {
    const path = "/log/" + i.toString()
    const text = value(path + "/text")
    if (text == "ダウト成功") result = 1
    else if (text == "ダウト失敗") result = -1
    else if (text.startsWith("宣言(")) {
      if (value(path + "/seat") == author) trend += result
      result = 0
    }
  }
  bluff = min(990, max(0, bluff + max(-2, min(2, trend)) * (level - 2) * 20))
}

// 見送りで相手の上がりが確定するなら、必ず疑う。
function evaluate(i: i32): i32 {
  if (i == pass) {
    if (afterSize("/ranks") > 0) return -100000
    if (remaining == 0) return -1500
    return afterValue("/turn") == value("/turn") ? 300 : 0
  }
  // 場札を何度も引き取る長期戦では、上がりの近い相手を止めることに絞る。
  if ((playCount() >= 52 && remaining > 1) || (playCount() >= 104 && remaining > 0)) return -1
  // 相手に引き取らせる利益は他の席とも分け合う。失敗時の損失は自分で負う。
  const pile = afterSize("/field")
  const gain = 1000 + pile * 1000 / (players - 1)
  const cost = 1000 + pile * 1000
  const outcome = afterValue("/turn") == author ? gain : -cost
  // 場が1周分増えるごとに、また宣言が2周するごとに引き取りの危険を重く見る。
  const risk = remaining == 0 ? 1 : 1 + pile / 13 + playCount() / 26
  const expected = (gain * bluff - cost * (1000 - bluff) * risk) / 1000
  // 上級ほど仮の配札1回の結果よりも、見えている札からの推定を重く見る。
  return (expected * (5 + strength) + outcome * (5 - strength)) / 10
}

export function choose(level: i32, seed: i32): i32 {
  const n = count()
  const pause = 510 + (seed & 255)
  delay(pause)
  if (n == 1) return 0
  // 入門が疑うのは序盤の少量の場で嘘と断定できたときだけ。
  // 最後の宣言は見送り、引き取りの繰り返しを防ぐ。
  if (level == 1) {
    if (pass >= 0)
      return certain && remaining > 0 && size("/field") <= players && playCount() <= 13 ? challenge : pass
    for (let i = 0; i < n; i++) if (plan(i) == claim) return i
    return (seed & 0xffff) % n
  }
  if (certain) return challenge
  strength = level
  if (pass >= 0) delay(pause + 500 - abs(500 - bluff))
  else delay(pause + min(n, 8) * 45 + (copies[claim] ? 0 : 260))
  let best = -1, high = rejected
  for (let j = 0; j < n; j++) {
    const i = (j + (seed & 0xffff)) % n
    const score = pass >= 0 ? sampleWith(i, 0, evaluate) : playScore(plan(i), level)
    if (score > high) {
      high = score
      best = i
    }
  }
  return best
}
