// 中級bot（level 3）
const replyTrials = 8
const exactCounters = false
const lastDivisor = 13

function scorePlay(i: i32): i32 {
  return plan(i) + (100 - replies(i)) * 2
}
