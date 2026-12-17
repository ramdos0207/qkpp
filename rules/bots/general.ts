import { count, sample, rejected, delay, digits, kind, used, revision } from "./sdk"

// フラットモンテカルロ。札が減らない操作や、宣言の確認もほかの手と同様に試す。
export function choose(level: i32, seed: i32): i32 {
  let best = -1, high = rejected
  const n = count()
  // 単独のボタンに選択の余地はない。手番が長引いたらパスも比較する。
  if (n == 1) return 0
  let hasPlay = false
  for (let i = 0; i < n; i++) if (used(i) > 0) hasPlay = true
  for (let j = 0; j < n; j++) {
    const i = (j + (seed & 0xffff)) % n
    let total = 0, visits = 0
    for (let k = 0; k < 1 + level / 2; k++) {
      const result = sample(i, 1)
      if (result == rejected) break
      total += result
      visits++
    }
    // 自分が札を使わない操作では、相手の返答で勝負を賭けるよりパスを優先する。
    const bonus = kind(i) == 3 ? (!hasPlay && revision() > 80 ? 2000 : 90) : used(i) * 110
    const score = visits ? total / visits + bonus : rejected
    if (score > high) {
      high = score
      best = i
    }
  }
  delay(520 + 70 * level + (best < 0 ? 0 : digits(best) * 90))
  // 非公開の独自状態を復元できない卓でも画面上の操作を試せるようにする。
  return best < 0 && n > 0 ? (seed & 0xffff) % n : best
}
