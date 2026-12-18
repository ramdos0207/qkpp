// 半素数大富豪。素数の積を覚え、Xの置き換えと式による上がりも探す。
import {
  startBook, loadBook, remember, width, shortlist, matchUsed, prioritize, addBookCandidates,
  cover, addFormCandidates, formOptions, compareTrials, param
} from "./sdk"

export function generate(level: i32, seed: i32): void {
  formOptions(false, true)
  startBook()
  loadBook("composite", level)
  if (param("base") == "10") {
    remember("4 6 9 T")
    const primes = [2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59, 61, 67, 71]
    const limit = min(primes.length, 5 + 3 * level)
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
  const n = shortlist(256, width())
  for (let i = 0; i < n; i++) {
    const finish = level >= 3 && cover(i) == 1
    prioritize(i, matchUsed(i) * 10 + (finish ? 5 : 0))
  }
  addBookCandidates(12)
  addFormCandidates()
}

export function choose(level: i32, seed: i32): i32 {
  formOptions(false, true)
  return compareTrials(level, seed, true)
}
