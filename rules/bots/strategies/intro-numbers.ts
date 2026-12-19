// 素数・半素数・合成数大富豪で共用する。
import * as intro from "./sdk"

// 式では場に出す左辺の枚数を数える。
function allowedWidth(level: i32, width: i32): bool {
  return level > 2 || width <= 4
}

// 長引いた局では各ゲームの通常の採点に戻して手札を減らす。
function gentlePlay(level: i32): bool {
  return level == 1 && intro.size("/log") <= 24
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
    const w = intro.matchWidth(i)
    if (!allowedWidth(1, w)) continue
    const value = intro.matchValue(i)
    if (width && !stronger(value, before, reverse)) continue
    if (intro.matchUsed(i) == intro.hand()) {
      intro.prioritize(i, 10000)
      return intro.addBookCandidates(1)
    }
    const special = !intro.matchEquation(i) && (value == "X" || value == "57" || value == "1729")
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
  // Xの1枚出しは場の数字との比較を受けない。局面編集で場がXでも出せる。
  if (a == "X" || b == "X") return a == "X"
  if (a == b) return false
  return greater(a, b) != reverse
}

// 人間の対局で頻出した宣言を優先する。出現回数の区切りは docs/bot.md を参照。
// 札の区切り方が異なる場合も同じ十進数として扱い、式と式なしの数は分ける。
function familiarity(n: string, equation: bool): i32 {
  if (equation) {
    if (n == "1313" || n == "1312") return 3
    if (n == "131312" || n == "10" || n == "9" || n == "8") return 2
    if (n == "64" || n == "6" || n == "13131312" || n == "125" || n == "13131112" ||
        n == "4" || n == "121" || n == "49" || n == "128" || n == "611" || n == "1310" || n == "4489") return 1
    return 0
  }
  if (n == "131311" || n == "13111211" || n == "13" || n == "1313121011" || n == "1313121311") return 3
  if (n == "1213" || n == "11" || n == "131313121211" || n == "13101211" || n == "131312121011" ||
      n == "5" || n == "2" || n == "89" || n == "811" || n == "911" || n == "8121011" ||
      n == "1310101211" || n == "3" || n == "121013" || n == "7" || n == "131213") return 2
  return 0
}
