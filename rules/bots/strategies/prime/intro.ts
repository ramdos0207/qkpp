// 入門bot（level 1）
const replyTrials = 0
const exactCounters = false
const lastDivisor = 13

function scorePlay(i: i32): i32 {
  const n = candidateValue(i)
  const familiar = !equation(i) && (n == "57" || n == "1213")
  return used(i) * 45 + random(140) + (familiar ? 95 : 0) - (n == "1729" ? 100 : 0)
}
