import { count, sample, rejected, foul, kind, used, digits, delay } from "./sdk"

// まず onPlay で拒否・誤宣言を除く。合法手を一巡ずつ試し、最初の手に試行が偏るのを防ぐ。
export function choose(level: i32, seed: i32): i32 {
  const legal = new Array<i32>()
  const totals = new Array<i32>()
  const visits = new Array<i32>()
  for (let i = 0; i < count(); i++) {
    const result = sample(i, 0)
    if (result <= foul) continue
    legal.push(i)
    totals.push(result)
    visits.push(1)
    if (legal.length >= 4 + 2 * level) break
  }
  const n = legal.length
  if (n == 0) return -1
  for (let k = 0; k < 1 + level; k++) {
    let changed = false
    for (let j = 0; j < n; j++) {
      const slot = (j + (seed & 0xffff)) % n
      const value = sample(legal[slot], 1 + level / 2)
      if (value == rejected) continue
      totals[slot] += value
      visits[slot]++
      changed = true
    }
    if (!changed) break
  }
  let best = -1, high = rejected
  for (let j = 0; j < n; j++) {
    const i = legal[j]
    const priority = kind(i) == 1 ? 400 + 40 * used(i) : kind(i) == 2 ? 180 : 0
    const score = priority + totals[j] / visits[j]
    if (score > high) {
      high = score
      best = i
    }
  }
  delay(540 + 80 * level + (best < 0 ? 0 : digits(best) * 100))
  return best
}
