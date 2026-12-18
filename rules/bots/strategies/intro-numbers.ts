// 素数・半素数・合成数大富豪の入門botで共用する。
import * as intro from "./sdk"

// 長引いた局では各ゲームの通常の採点に戻して手札を減らす。
function gentlePlay(level: i32, limit: i32 = 24): bool {
  return level == 1 && intro.size("/log") <= limit
}

function shown(id: string): bool {
  for (let i = 0; i < intro.size("/displays"); i++) {
    if (intro.value("/displays/" + i.toString() + "/id") == id) return true
  }
  return false
}

// 上がれるときは上がる。普段は少ない枚数で相手が返しやすい数を選ぶ。
function offerGentlePlay(before: string, reverse: bool): i32 {
  const width = intro.width()
  const n = intro.shortlist(1200, width)
  let best = -1, priority = -1, number = ""
  for (let i = 0; i < n; i++) {
    const value = intro.matchValue(i)
    if (width && !stronger(value, before, reverse)) continue
    if (intro.matchUsed(i) == intro.hand()) {
      intro.prioritize(i, 10000)
      return intro.addBookCandidates(1)
    }
    const special = !intro.matchEquation(i) && (value == "X" || value == "57" || value == "1729")
    const w = intro.matchWidth(i)
    // 残り1〜2枚が出せなくなる形は避ける。場流しと革命は他に手がないときに使う。
    const stuck = intro.hand() - intro.matchUsed(i) <= 2 && intro.cover(i) != 1
    const p = special ? 0 : (stuck ? 1 : 2) * (intro.hand() + 1) - w
    if (p > priority || (p == priority && stronger(number, value, reverse))) {
      best = i
      priority = p
      number = value
    }
  }
  if (best < 0) return 0
  intro.prioritize(best, 1)
  return intro.addBookCandidates(1)
}

// 十進の桁列は整数に収まらないことがある。
function greater(a: string, b: string): bool {
  return a.length == b.length ? a > b : a.length > b.length
}

function stronger(a: string, b: string, reverse: bool): bool {
  // 単独Xは場の数字との比較を受けない。局面編集で場がXでも出せる。
  if (a == "X" || b == "X") return a == "X"
  if (a == b) return false
  return greater(a, b) != reverse
}
