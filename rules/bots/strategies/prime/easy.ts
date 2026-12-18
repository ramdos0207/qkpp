// 初級bot（level 2）
const replyTrials = 0
const exactCounters = false
const lastDivisor = 13

function scorePlay(i: i32): i32 {
  return used(i) * 60 + plan(i) / 4 + random(50)
}
