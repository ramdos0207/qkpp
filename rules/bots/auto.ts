// 戦略を同梱していないプリセット用。表示された操作とその入力欄から選ぶ。
import { addFormCandidates, compareTrials } from "./sdk"

export function generate(level: i32, seed: i32): void {
  addFormCandidates()
}

export function choose(level: i32, seed: i32): i32 {
  return compareTrials(level, seed)
}
