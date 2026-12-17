// choose(level, seed) は候補の番号を返す。自分で組み立てるなら return submit(JSON)。
@external("bot", "query")
declare function query(key: i32, index: i32, arg: i32): i32
@external("bot", "submit")
export declare function submit(json: string): i32

export function count(): i32 { return query(0, 0, 0) }
export function hand(): i32 { return query(1, 0, 0) }
export function width(): i32 { return query(2, 0, 0) }
export function rank(i: i32): i32 { return query(3, i, 0) }
export function cardId(i: i32): i32 { return query(4, i, 0) }
export function used(i: i32): i32 { return query(5, i, 0) }
export function digits(i: i32): i32 { return query(6, i, 0) }
// 0 その他、1 出す、2 引く、3 パス
export function kind(i: i32): i32 { return query(7, i, 0) }
export function plan(i: i32): i32 { return query(8, i, 0) }
export function guess(i: i32): bool { return query(9, i, 0) != 0 }
export function digit(i: i32, j: i32): i32 { return query(10, i, j) }
// 伏せ札を配り直す。素数大富豪の専用思考中は使えない。
export function sample(i: i32, depth: i32): i32 { return query(11, i, depth) }
export function replies(i: i32): i32 { return query(12, i, 0) }
export function equation(i: i32): bool { return query(13, i, 0) != 0 }
export function delay(ms: i32): void { query(14, ms, 0) }
export function revision(): i32 { return query(15, 0, 0) }
// 自席の表示または候補を JSON 文字列で取得する。
export function json(index: i32 = -1): string {
  const size = query(16, index, 0)
  const buffer = new ArrayBuffer(size)
  query(17, changetype<i32>(buffer), 0)
  return String.UTF16.decode(buffer)
}
export const rejected = -1000000
export const foul = -500000
