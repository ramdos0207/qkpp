import { compareTrials } from "./sdk"

// generate を省略すると、自動選択で作った候補を受け取る。
export function choose(level: i32, seed: i32): i32 {
  return compareTrials(level, seed)
}
