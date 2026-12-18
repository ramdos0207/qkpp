// 上級bot（level 4）
const replyTrials = 16
const exactCounters = false
const lastDivisor = 19

function scorePlay(i: i32): i32 {
  const risk = replies(i)
  return plan(i) + (100 - risk) * 3 + (risk == 0 && used(i) >= 2 ? 130 : 0)
}
