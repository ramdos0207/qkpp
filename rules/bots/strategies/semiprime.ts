// 半素数大富豪。素数の積を覚え、Xの置き換えと式による上がりも探す。
import {
  startBook, remember, width, shortlist, matchUsed, prioritize, addBookCandidates,
  cover, addFormCandidates, formOptions, compareTrials, param, enabled, hasPlayRule,
  addCandidate, addRandomPlay, display, candidateValue, matchValue, matchEquation,
  hand, used, count, kind, guess, plan, delay, digits, matchWidth, matchCount
} from "./sdk"

let prepared = false
let reversed = false
let before = ""
let ready = false
const primes = [2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59, 61, 67, 71, 73, 79, 83, 89, 97]
const productLimits = [0, 9, 10, 11, 13, 25]
const trialLimits = [0, 4, 4, 5, 7, 11]

function beats(n: string): bool {
  return !width() || stronger(n, before, reversed)
}

export function generate(level: i32, seed: i32): void {
  prepared = param("base") == "10" && param("kind") == "semiprime" &&
    hasPlayRule("numbers") && hasPlayRule("prime") && hasPlayRule("factors") &&
    hasPlayRule("cut") && hasPlayRule("joker") && hasPlayRule("revolution")
  if (prepared) {
    if (enabled("draw")) addCandidate('{"id":"draw"}')
    if (enabled("pass")) addCandidate('{"id":"pass"}')
    before = display("number")
    reversed = shown("revolution")
  }
  startBook()
  rememberEquations(level)
  if (param("base") == "10") {
    remember("4 6 9 T")
    const limit = productLimits[level]
    for (let i = 0; i < limit; i++) {
      const row = new Array<string>()
      for (let j = i; j < limit; j++) {
        const digits = (primes[i] * primes[j]).toString()
        if (digits.length == 1) continue
        // 例：121 は A2A と QA のどちらでも出せる。
        row.push(digits.replaceAll("1", "A"))
        for (let k = 0; k + 1 < digits.length; k++) {
          if (digits.charAt(k) != "1" || digits.charAt(k + 1) > "3") continue
          const face = "TJQK".charAt(digits.charCodeAt(k + 1) - 48)
          row.push((digits.slice(0, k) + face + digits.slice(k + 2)).replaceAll("1", "A"))
        }
      }
      remember(row.join(" "), true)
    }
  }
  if (prepared && gentlePlay(level) && (seed & 255) < 145 && offerGentlePlay(before, reversed)) return
  const n = shortlist(256, width())
  ready = (level >= 3 || level == 1) && cover(-1) == 1
  for (let i = 0; i < n; i++) {
    const number = matchValue(i)
    if (!allowedWidth(level, matchWidth(i))) continue
    if (prepared && !beats(number)) continue
    const take = matchUsed(i)
    const finish = cover(i) == 1
    const cut = !matchEquation(i) && (number == "57" || number == "X")
    const bonus = take == hand() ? 10000 : finish ? (cut ? 1500 : 300) : 0
    let score = take * 90 + bonus + (cut ? 50 : 0) + familiarity(number, matchEquation(i)) * 30
    if (level == 5 && !finish && take < hand()) {
      if (hand() - take == 1) score -= 220
      score -= matchCount(i, 14) * 90
      score += number.length * 60
    }
    prioritize(i, score)
  }
  addBookCandidates(24)
  if (!prepared) {
    formOptions(false, true)
    addFormCandidates()
    return
  }
  const w = width() || min(hand(), level <= 3 ? 4 : 2 + level)
  if (w < 2 || w > 8 || w > hand() || !allowedWidth(level, w)) return
  for (let i = 0; i < (level == 5 ? 50 : 4 + 4 * level); i++) addRandomPlay(w)
}

// 小さな素因数を1つ見つけた後、商を同じ範囲で試し割りする。
// 2なら積を説明できる。1は商の素数性が未確認。0なら見送る。
function check(n: i32, level: i32): i32 {
  // 残り4枚なら入門でも7まで調べて上がりを探す。
  const limit = level == 1 && hand() > 4 ? 3 : trialLimits[level]
  for (let i = 0; i < limit; i++) {
    const p = primes[i]
    if (n % p) continue
    const q = n / p
    if (q <= 1) return 0
    for (let j = 0; j < limit; j++) {
      const d = primes[j]
      if (d * d > q) return 2
      if (q % d == 0) return 0
    }
    return 1
  }
  return 0
}

export function choose(level: i32, seed: i32): i32 {
  if (!prepared) {
    formOptions(false, true)
    return compareTrials(level, seed, true)
  }
  let draw = -1, pass = -1, best = -1, high = -1, attempt = -1
  const avoidJoker = shown("jokerWarning")
  for (let i = 0; i < count(); i++) {
    if (kind(i) == 2) { draw = i; continue }
    if (kind(i) == 3) { pass = i; continue }
    if (avoidJoker && candidateValue(i) == "X") continue
    let score = plan(i)
    if (guess(i)) {
      if (digits(i) > 8) continue
      const number = candidateValue(i)
      if (!beats(number)) continue
      const certainty = check(I32.parseInt(number), level)
      if (certainty == 1 && attempt < 0) attempt = i
      if (certainty != 2) continue
      score = used(i) * 85 + (used(i) == hand() ? 10000 : 0)
    }
    if (score > high) { high = score; best = i }
  }
  // 暗記外の長い返しや上がりでだけ、商が素数か分からないまま挑戦する。
  if (attempt >= 0 && !ready && (best < 0 && width() > 0 ||
      used(attempt) == hand() && high < 500 && (seed & 3) == 0)) best = attempt
  if (best < 0) best = ready && pass >= 0 ? pass : draw >= 0 ? draw : pass
  if (best >= 0) delay(520 + (seed & 255) + 110 * digits(best) + (guess(best) ? 750 : 0))
  return best
}
