// 達人bot（level 5）
const replyTrials = 24
const exactCounters = true
const lastDivisor = 23

function scorePlay(i: i32): i32 {
  const risk = replies(i)
  const endgame = hand() - used(i) <= 4
  return plan(i) + (100 - risk) * (endgame ? 6 : 3) + (risk == 0 ? 180 : 0)
}
