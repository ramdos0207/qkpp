// 同じ数字の組と同じマークの階段に絞る。返しも場と同じ枚数だけを試す。
import { formOptions, addFormCandidates, compareTrials } from "./sdk"

export function generate(level: i32, seed: i32): void {
  formOptions(true, true)
  addFormCandidates()
}

export function choose(level: i32, seed: i32): i32 {
  // 8切りで手番を保てるか、革命後に相手が返せるかを配り直して比較する。
  formOptions(true, true)
  return compareTrials(level, seed, true)
}
