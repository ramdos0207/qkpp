// Bot SDK v1
// choose(level, seed) は候補の番号を返す。自分で組み立てるなら return submit(JSON)。
@external("bot", "query")
declare function query(key: i32, index: i32, arg: i32): i32
// choose 専用。
@external("bot", "submit")
export declare function submit(json: string): i32

// generate と choose の両方で使える関数。
export function count(): i32 { return query(0, 0, 0) }
export function hand(): i32 { return query(1, 0, 0) }
export function width(): i32 { return query(2, 0, 0) }
export function rank(i: i32): i32 { return query(3, i, 0) }
export function cardId(i: i32): i32 { return query(4, i, 0) }
export function used(i: i32): i32 { return query(5, i, 0) }
// 主な札の値を十進数で表した桁数。Xの1枚出しなど数でないものは0。
export function digits(i: i32): i32 { return query(6, i, 0) }
// 0 その他、1 出す、2 引く、3 パス
export function kind(i: i32): i32 { return query(7, i, 0) }
export function plan(i: i32): i32 { return query(8, i, 0) }
export function guess(i: i32): bool { return query(9, i, 0) != 0 }
// 左から0始まり。数字のない位置は−1。
export function digit(i: i32, j: i32): i32 { return query(10, i, j) }
// 伏せ札を配り直して試行する。拒否は rejected、試行上限は exhausted、誤宣言は foul。
export function sample(i: i32, depth: i32): i32 { return query(11, i, depth) }
// 候補を試し、自分の席から見た試行後の局面を evaluate で採点する。
// depth は追加で進める操作数（0〜3）。拒否と試行上限では採点せず、各エラー値を返す。
export function sampleWith(i: i32, depth: i32, evaluate: (index: i32) => i32): i32 {
  const status = query(23, i, depth)
  if (status != 1) return status
  const score = evaluate(i)
  query(56, 0, 0)
  return score
}
// 次の2つは sampleWith の evaluate 専用。試行前の情報は引き続き value / size で読める。
export function afterValue(path: string): string { return read(query(18, changetype<i32>(path), 1)) }
export function afterSize(path: string): i32 { return query(19, changetype<i32>(path), 1) }
export function replies(i: i32): i32 { return query(12, i, 0) }
export function equation(i: i32): bool { return query(13, i, 0) != 0 }
export function delay(ms: i32): void { query(14, ms, 0) }
export function revision(): i32 { return query(15, 0, 0) }
// 自席の表示または候補を JSON 文字列で取得する。
export function json(index: i32 = -1): string {
  return read(query(16, index, 0))
}
function read(size: i32): string {
  const buffer = new ArrayBuffer(size)
  query(17, changetype<i32>(buffer), 0)
  return String.UTF16.decode(buffer)
}
// 自席の表示を JSON Pointer で参照する。例: value("/players/0/active")
// 文字列、数値、真偽値は文字列で、それ以外は空文字で返す。
export function value(path: string): string { return read(query(18, changetype<i32>(path), 0)) }
// 配列の長さ。配列でなければ -1。
export function size(path: string): i32 { return query(19, changetype<i32>(path), 0) }
export function display(id: string, seat: i32 = -1): string {
  const n = size("/displays")
  for (let i = 0; i < n; i++) {
    const path = "/displays/" + i.toString()
    if (value(path + "/id") == id && (seat < 0 || value(path + "/seat") == seat.toString()))
      return value(path + "/value")
  }
  return ""
}
// 入力待ちで無効なボタンも含めて、自席に表示された操作かを調べる。
export function hasAction(id: string): bool {
  const n = size("/actions")
  for (let i = 0; i < n; i++) if (value("/actions/" + i.toString() + "/id") == id) return true
  return false
}
// 表示中の操作が有効かを調べる。
export function enabled(id: string): bool {
  for (let i = 0; i < size("/actions"); i++) {
    const path = "/actions/" + i.toString()
    if (value(path + "/id") == id && value(path + "/enabled") == "true") return true
  }
  return false
}

// オンラインでは全席が自動選択、試し対局では比較用を含む全席がbotなら真。
export function localBotsOnly(): bool { return query(20, 0, 0) != 0 }
// この局で受理された play の回数。時間切れや別の操作は含まない。
export function playCount(): i32 { return query(21, 0, 0) }
// サーバーの自作botの思考期限までのミリ秒。試し対局など時間枠がなければ0。
export function remainingMs(): i32 { return query(24, 0, 0) }
// 思考期限に備えて入力の写しを暫定手として保存する。通常は choose の戻り値が優先される。
export function saveBest(i: i32): i32 { return query(25, i, 0) }
export const exhausted = -1000001
export const rejected = -1000000
export const foul = -500000

// プリセットの公開設定。卓の作成方法や作品名によらず、同じ設定を参照する。
export function param(name: string): string { return read(query(53, changetype<i32>(name), 0)) }
export function hasPlayRule(id: string): bool { return query(54, changetype<i32>(id), 0) != 0 }
// 配る前のデッキ全体に含まれる指定ランクの総数。ビット r がランク r に対応する。
export function deckCount(mask: i32): i32 { return query(55, mask, 0) }

// フォーム候補と試行中の応手を同じ条件で作る。
// groupsOnly は同ランクの組・階段に限定、preferWidth は場と同枚数の組を優先する。
export function formOptions(groupsOnly: bool, preferWidth: bool): void {
  query(52, i32(groupsOnly), i32(preferWidth))
}
// 未知の札を配り直して、各席の指定ランクの枚数を数える。実際の配札にはアクセスしない。
export function sampleCounts(mask: i32, draw: bool = false): void { query(40, mask, i32(draw)) }
export function sampledCount(seat: i32): i32 { return query(41, seat, 0) }
// 直近の仮配札で式の右辺を含む札が揃うか。Xを代用し、数の判定はしない。
export function sampledCanMake(seat: i32, pattern: string): bool {
  return query(57, seat, changetype<i32>(pattern)) != 0
}
export function setReplies(i: i32, percent: i32): void { query(44, i, percent) }
// 式の左辺の値。Xの宣言を反映し、Xの1枚出しは "X"、札なしは空文字。
export function candidateValue(i: i32): string { return read(query(45, i, 0)) }
export function candidateWidth(i: i32): i32 { return query(46, i, 0) }

// 出す札のうち、左辺の pos 番目に対応する自分の手札の位置。該当なしは−1。
export function candidateHandIndex(i: i32, pos: i32): i32 { return query(58, i, pos) }

// 以下は generate 専用。
// generate(level: i32, seed: i32): void を公開すると、空の候補一覧から始まる。
// generate の中で合計で最大200件を登録できる。戻り値は候補番号、hint は plan(i) で読める。
export function addCandidate(input: string, hint: i32 = 0): i32 {
  return query(22, changetype<i32>(input), hint)
}
// フォームから追加した件数を返す。同じ手番で2回目以降は0。
export function addFormCandidates(): i32 { return query(27, 0, 0) }

// 札の組み合わせを照合する。公開済みの次の札を加えて調べる場合は true。
// その場合は予測専用で、候補には追加できない。
export function startBook(draw: bool = false): i32 { return query(29, i32(draw), 0) }
// remember と loadBook は新しく一致した件数を返す。
// 空白区切りの定型を追加。例 "AA 234 57"。Xによる代用は任意。
export function remember(patterns: string, wild: bool = false): i32 {
  return query(30, changetype<i32>(patterns), i32(wild))
}
// 同じブックは startBook 以降にまだ読んでいないレベルだけ追加する。
export function loadBook(name: string, level: i32): i32 {
  return query(31, changetype<i32>(name), level)
}
export function matches(): i32 { return query(32, 0, 0) }
// 枚数を指定して候補を絞る。0なら全枚数から均等に残す。番号は振り直す。
export function shortlist(limit: i32, width: i32 = 0): i32 { return query(49, limit, width) }
// 以降に登録する定型を十進数の大小で絞る。残り札の組み切りには全件使う。
export function bookBound(number: string, smaller: bool = false): void {
  query(51, changetype<i32>(number), i32(smaller))
}
export function matchTotal(i: i32, mask: i32): i32 { return query(50, i, mask) }
export function matchWidth(i: i32): i32 { return query(33, i, 0) }
export function matchUsed(i: i32): i32 { return query(33, i, 1) }
// ビット r が立っていればランク r の札を含む。
export function matchMask(i: i32): i32 { return query(33, i, 2) }
export function leftoverMask(i: i32): i32 { return query(33, i, 3) }
export function matchEquation(i: i32): bool { return query(33, i, 4) != 0 }
export function matchCount(i: i32, rank: i32): i32 { return query(33, i, 5 + rank) }
export function matchValue(i: i32): string { return read(query(34, i, 0)) }
export function matchCardId(i: i32, pos: i32): i32 { return query(48, i, pos) }
// 採点した組み合わせを優先度の高い順に play 候補へ変換する。
export function prioritize(i: i32, score: i32): void { query(35, i, score) }
// 追加した件数を返す。
export function addBookCandidates(limit: i32): i32 { return query(36, limit, 0) }
// 0〜2手を使った後、残りが空か定型で出し切れれば1、残れば0、札が重複すれば−1。
// cover(-1) は場の制約を外して今の手札全体を調べる。
export function cover(i: i32, second: i32 = -1, repeats: i32 = 0): i32 {
  return query(37, i, (second << 8) | clampRepeats(repeats))
}
function clampRepeats(n: i32): i32 { return min(16, max(0, n)) }
export function substitute(rule: string, minWidth: i32 = 1): void { query(38, changetype<i32>(rule), minWidth) }
export function repeatPattern(pattern: string): void { query(39, changetype<i32>(pattern), 0) }
export function addRandomPlay(n: i32): i32 { return query(42, n, 0) }
export function dropLast(): void { query(43, 0, 0) }
export function markGuess(i: i32): void { query(47, i, 0) }

// generate と choose の両方で使える。
// モンテカルロで手を比較する。事前に検査する卓では合法手を一巡ずつ試す。
// 独自の非公開状態を復元できない卓では、表示された手も選択肢に残す。
export function compareTrials(level: i32, seed: i32, checkFirst: bool = false): i32 {
  const n = count()
  if (!checkFirst && n == 1) return 0
  const legal = new Array<i32>()
  const totals = new Array<i32>()
  const visits = new Array<i32>()
  let hasPlay = false
  for (let i = 0; i < n; i++) {
    if (used(i) > 0) hasPlay = true
    const score = checkFirst ? sample(i, 0) : 0
    if (score == exhausted) break
    if (score <= foul) continue
    legal.push(i)
    totals.push(score)
    visits.push(i32(checkFirst))
    if (checkFirst && legal.length >= 4 + 2 * level) break
  }
  const m = legal.length
  if (!m) return -1
  const offset = (seed & 0xffff) % m
  const rounds = checkFirst ? 1 + level : 1
  const trials = checkFirst ? 1 : 1 + level / 2
  const depth = checkFirst ? 1 + level / 2 : 1
  let done = false
  for (let k = 0; k < rounds && !done; k++) {
    let changed = false
    for (let j = 0; j < m && !done; j++) {
      const slot = (j + offset) % m
      for (let t = 0; t < trials; t++) {
        const score = sample(legal[slot], depth)
        if (score == exhausted) { done = true; break }
        if (score == rejected) break
        totals[slot] += score
        visits[slot]++
        changed = true
      }
    }
    if (!changed) break
  }
  let best = -1, high = rejected
  for (let j = 0; j < m; j++) {
    const slot = checkFirst ? j : (j + offset) % m
    if (!visits[slot]) continue
    const i = legal[slot]
    const bonus = checkFirst
      ? kind(i) == 1 ? 400 + 40 * used(i) : kind(i) == 2 ? 180 : 0
      : kind(i) == 3 ? (!hasPlay && revision() > 80 ? 2000 : 90) : used(i) * 110
    const score = totals[slot] / visits[slot] + bonus
    if (score > high) { high = score; best = i }
  }
  const length = best < 0 ? 0 : digits(best)
  delay(checkFirst ? 540 + 80 * level + length * 100 : 520 + 70 * level + length * 90)
  return !checkFirst && best < 0 ? offset : best
}
