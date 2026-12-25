# AssemblyScript の組み込み API

[イベントで組み立てる名前付きルール](rule-events.md)で使う API。[バインディング](../frontend/src/rules/events/sdk.as)と[実行環境](../engine/src/events/host.rs)は試し対局とオンライン対局で共通。

**札を動かす命令は `card.move(destination)` の1つにする。** どの札を、どこへ、どんな順番で、何枚移すかは AssemblyScript で書く。ドロー、配札、パス、場流し、得点計算などは、作者が読んで変更できる関数として配布する。

## 山札から引く

```ts
// 手番の人に1枚渡す
export function draw(): void {
  if (deck.length > 0) deck[0].move(currentPlayer)
}
```

複数枚引く処理を使い回したければ、ルールの作者が次の関数を[プリセットの共通関数](rule-events.md#プリセットの共通関数)として登録できる。`Draw` は作者が付けた名前で、ほかのルールからも `Draw(2)` のように呼べる。

```ts
export function Draw(n: i32): i32 {
  let count = 0
  while (count < n && deck.length > 0) {
    deck[0].move(currentPlayer)
    count++
  }
  return count
}
```

山札が上から A、2、3 なら、2回の移動で A、2 がこの順に手札に加わり、次の `deck[0]` は3になる。毎回先頭を取るので、ループの添字を使って `deck[i]` と書くと1枚飛ばしてしまう。

この関数は「足りなければ引けるだけ引く」というルール。必ず2枚引くなら操作の有効条件を `deck.length >= 2` にする。捨て札から補充するなら、その処理も作者が書く。どの方法も選ばなければ自動補充は起こらない。

## 組み込みの一覧

### 札とプレイヤー

| 名前 | 内容 | 例 |
| --- | --- | --- |
| `deck` | [プリセットの構成](rule-events.md#デッキ構成)から作る山札。先頭が一番上、末尾が一番下 | `deck[0].rank`、`deck[0].move(currentPlayer)` |
| `field` | 1つの場を表す `Play[]`。1行が1手、末尾が最新 | `field[0][0].move(discard)` |
| `discard` | 捨て札。先頭が最も古い | `discard[0].move(deck)` |
| `players` | 席順のプレイヤー列。席番号は0始まり | `players[i].hand[j].suit` |
| `currentPlayer` | 現在の手番の人。予約した次の手番が始まるまで変わらない | `currentPlayer.seat` |
| `viewer` | `onView` と画面の評価で、表示を受け取る対局者または観戦者 | `viewer.player`、`viewer.spectator` |
| `form` | 操作の入力途中の内容。画面の条件を評価するときに読む | `form.cards.length`、`form.has("target")` |
| `action` | 操作ID、選択した札と追加の入力、判定タグ | `action.cards[0].move(field)`、`action.int("target")`、`action.tag` |
| `history` | 現在の局の確定済みの操作履歴 `Record[]`。非公開情報を含み、先頭が最も古い | `history.length`、`history[i]` |
| `games` | 同じ連戦で終了した局の読み取り専用配列。先頭が第1局 | `games[0].players[i].place` |

- スートなしの数字札は `card.rank` が札の数、`card.suit` が0、`card.symbol` が十進表記になる。14の札とXはどちらもランク14なので、Xを調べるには `card.symbol == "X"` を使う。通常札とXの宣言欄は数字札には適用されない。
- `Card` は札1枚への参照。ルールは山札や他人の手札を含め、すべての札の `.rank` と `.suit` を読める。Xの宣言値や、札の強さはルール側で解釈する。
- `Player` は `.seat`、`.hand`、`.active`、`.disqualified`、`.place`、`.state` を持つ。`card.move(player)` の移動先はその席の手札。自動交換では `players[i].hand[j].move(players[k])` のように移動できる。対局者が入力した札についてはエンジンが所有を確認する。
- `action` は操作の処理中とその数譜の生成時に、`currentPlayer` は手番がある間に使える。開局時には `players[i]` で席を指定する。出す札を受理したときのタグは `onResolve` や数譜の生成時に `action.tag` から読める。既定値は空文字。
- [時間切れ](rule-events.md#時間切れ)の `onTimeup()` とそれに続く `onResolve()` では、`currentPlayer` は時間切れになった人で、`action.cards` は空。時間切れの効果はルールが決める。
- [投了・途中退出](rule-events.md#投了と途中退出)の `onLeave(player: Player)` では、`player.active` はすでに偽。退出者の札と状態は `player.hand` と `player.state` で参照する。手番外の退出では `currentPlayer` と `playerState` は手番の人を指す。

### 札の宣言値

プリセットで宣言できる札、宣言が必要な条件、整数の範囲を設定する。X以外の札にも使える。宣言は選んだ札1枚ごとに結び付け、並べ替えや[繰り返し入力](rule-events.md#繰り返し入力と合成数出し)でも対応を保つ。

| プロパティ | 意味 | Xを7と宣言した例 |
| --- | --- | --- |
| `card.rank` | 実物の数字 | `14` |
| `card.declared` | 今回の宣言があるか | `true` |
| `card.declaration` | 宣言した整数。`declared` が真のときに使う | `7` |

0の宣言と未宣言は `card.declared` で区別する。たとえば宣言値を優先するルールでは `card.declared ? card.declaration : card.rank` と書く。宣言値は札が場にある間は維持し、場を離れたら移動先には持ち越さない。入力時の `action` と履歴には元の宣言を残す。

### 操作履歴

`history` は成立した操作を古い順に並べた読み取り専用の配列。手番を継続しても、ドローと札を出す操作は別々の要素になる。処理中の操作はまだ含まれず、確定後の `notation` からは参照できる。

| `Record` の項目 | 読めるもの |
| --- | --- |
| `record.player` | 操作した人。手番外の退出では退出した人 |
| `record.action` | 操作ID、入力時の札、宣言、追加の入力 |
| `record.tag` | 受理タグ。`record.action.tag` と同じ値 |
| `record.turn` | 局内の手番番号。同じ手番を続けた場合は同じ番号 |
| `record.moves` | 札を移した順に並べた移動履歴。各要素の `.card`、`.from`、`.to` が札、移動元、移動先を表す |
| `record.nextPlayer` | 操作後に手番を持つ人。終局時は `null` |
| `record.elapsed` | この操作で消費した持ち時間（ミリ秒） |

たとえば57を場に置いてすぐ流すと、同じ札について手札から場、場から捨て札への2回の移動が残る。各移動元・移動先は山札、場、捨て札、どの席の手札かを区別できる。手札は移動先に指定する `Player` と比較でき、`move.to == record.player` で操作した人の手札への移動を判定できる。履歴の札は参照専用で `move` できない。

### 連戦の履歴

[`games` の更新と連戦の区切り](rule-events.md#連戦)はエンジンが管理する。各要素はその局の終了時の状態と操作履歴を保持する。過去の札を動かしたり、過去の状態を書き換えたりはできない。

| 参照 | 読めるもの |
| --- | --- |
| `games.length` | 終了した局数。第1局の開始時は0、第1局の `onGameEnd` では1 |
| `games[games.length - 1].players[i].place` | 直近に終わった局の席iの順位。参照前に `games.length > 0` を確認する |
| `games[g].players[i].state["point"]` | 局の添字g、席iの終了時の得点 |
| `games[g].gameState["revolution"]` | その局の終了時の革命状態 |
| `games[g].history` | その局の操作履歴 |

### 操作の入力

プリセットの入力宣言に従って、操作の主となる札と追加の入力を読み分ける。たとえば[合成数出し](rule-events.md#繰り返し入力と合成数出し)では左辺を主な札、右辺の各因数を繰り返し入力の1行とする。

| API | 取得するもの | 使用例 |
| --- | --- | --- |
| `action.cards` | 主な札の列 | `52 = 2² × 13` の左辺の `[5, 2]` |
| `action.allCards` | 追加の入力を含む、この操作で選んだ札すべて | 同じ式の `[5, 2, 2, 2, 1, 3]` |
| `action.group(key)` | 指定した名前の札の列 | `action.group("extra")` |
| `action.groups(key)` | 繰り返し入力の行を入力順に並べた配列 | `const rows = action.groups("factors")` |
| `row.group(key)` | その行の指定した欄の札の列 | 上の式では `rows[1].group("base")` は `[1, 3]`、`rows[1].group("exponent")` は `[]` |
| `action.int(key)`、`row.int(key)` | 操作全体または行ごとの整数、選択肢、席番号 | `action.int("target")`、`row.int("target")` |

- `action.allCards` は `action.cards` の後に、追加の札を入力欄の宣言順で並べる。繰り返し部分は行ごとに欄の宣言順で読む。追加の札がなければ `action.cards` と同じ並びになる。
- 各列は入力時の札への参照を保つ。札を動かしても列の長さや順序は変わらない。同じ札を `action.cards` と `action.allCards` の両方から参照しても実物は1枚。
- 未入力の任意の札欄と0行の繰り返し入力は空配列を返す。指数の省略を1とみなすかどうかなど、空欄の意味はルールで決める。

[画面の表示・有効条件](rule-preset.md#操作と画面)を評価するときは、入力途中の `form` でも同じ `cards`、`allCards`、`group`、`groups`、`int` が使える。`form.has(key)` で入力済みか確認できる。たとえば `form.has("target")` は相手が未選択なら偽、席番号0を選んでいれば真になる。条件の評価中は札や対局状態を変更できない。

### 閲覧者と札の表示

[`onView` の使用例](rule-events.md#ルールの参照範囲と画面への公開)にあるように、閲覧者の既知情報は AssemblyScript で管理する。組み込みの `card.known` は設けない。

| 表示用 API | 意味 |
| --- | --- |
| `viewer.player` | 画面を見ている人の `Player`。観戦者なら `null` |
| `viewer.spectator` | 観戦者なら真 |
| `card.sameAs(other)` | 同じ局の同じ実物の札を指すか。同じ数字・スートでも別の札なら偽。入力と手札の照合に使う |
| `card.visible` | 今回の表示で、その閲覧者に札の表が見えるか。直前までの表示指定を反映する |
| `card.show()` | この閲覧者に札の表を見せる |
| `card.hide()` | この閲覧者に札を裏向きに見せる。実物の数字・スートは伏せ、公開の宣言値と枚数は残す |

`viewer` は [テキスト表示](rule-preset.md#テキスト表示)の `visible` や `value` など、画面の評価時にも参照できる。席ごとの表示関数は対象の `Player` を引数に取り、それ以外の位置では引数を取らない。条件は `bool`、表示する文字列は `string` で返す。

札の `visible`、`show()`、`hide()` は `onView` で使う。これらの表示指定は札の移動や State の変更を伴わない。`onView` は伏せた札も含む対局情報を読める。表示結果を適用するのは閲覧者に渡す局面、公開履歴、数譜であり、判定用の札や操作履歴は変わらない。

### 数譜の生成

操作に登録した [`notation` 関数](rule-notation.md#独自の書き方を指定するとき)は引数を取らず、手の本文を `string` で返す。対象の操作が確定した直後に呼ばれ、`action` から入力を、`history[history.length - 1]` から確定した結果を読み取れる。手番が移っていても操作した人の名前はエンジンが付ける。

数譜の生成時は閲覧者に公開する情報を使う。`Card.symbol` は札の表記（例として `A`、`7`、`K`、`X`、伏せ札は `?`）、`Player.name` はその数譜で使う表示名を返す。局面や履歴は変更できない。

### 場札の二次元配列

各行は札の配列と同じように添字で読める `Play`。`field[i][j]` で古い方から行 `i`、左から札 `j` を読める。どちらも0始まり。`field.length` は場に残っている手の数。

| `Play` の項目 | 意味 |
| --- | --- |
| `top[j]`、`top.length` | この手に残っている札と枚数 |
| `top.player` | 札を出した人 |
| `top.action` | 出したときの操作。札が一部取り除かれても元の入力を保持する |
| `top.tag` | その操作の受理タグ |
| `top.state` | その手だけに付ける文字列の連想配列。例として `top.state["kind"] = "straight"` |

開局時に山札から場に置いた札など、出した人や対応する操作がない場合は該当する項目が `null`、タグは空文字になる。直前の手と枚数を比べる判定は次のように書ける。

```ts
export function onPlay(): void {
  if (field.length == 0) return
  const top = field[field.length - 1]
  if (action.cards.length != top.length) return reject()
}
```

- `card.move(field)` でその操作の最初の札を置くと末尾に行ができる。同じ操作で続けて置いた札は、共通関数をまたいでも同じ行に移動順で加わる。パスや、札を置かない反則では行は増えない。
- 札を取り除くとその行が左に詰まる。行が空になればその行と `Play.state` を削除し、後の行を詰める。たとえば `[[1, 3], [2, 3]]` から `field[0][0]` を2回捨てると `[[3], [2, 3]]`、`[[2, 3]]` の順に変わる。
- 場の最後の札が離れると `field` は `[]` になり、`fieldState` がリセットされる。同じ操作でまた札を置けば新しい行ができる。配列を直接書き換えず、札の移動には `move` を使う。

### 設定と状態

| 名前 | 内容 | 例 |
| --- | --- | --- |
| `params` | プリセットで決めた読み取り専用の設定値 | `params.int("limit")` |
| `gameState` | 局全体 | `gameState["revolution"] = "1"` |
| `turnState` | 現在の手番 | `turnState["drawn"] = "1"` |
| `fieldState` | 現在の場 | `fieldState["number"] = "123456789012345678901"` |
| `playerState` | 手番の人の `.state`。他の席は `players[i].state` | `playerState["point"] = "10"` |
| `local` | 配置したルールごとに独立した上記4種類の状態 | `local.gameState["count"] = "1"` |
| `field[i].state` | 場の1手 | `field[i].state["strength"] = "12"` |

[すべての State](rule-events.md#ルールの状態を保存する連想配列) はキーと値が `string` で、未設定なら `""` を返す。数値として計算する場合はルールで変換する。`params` や `action.int` などの型付き入力は従来どおり各項目の型で読む。

### 多倍長整数と計算

通常の整数に収まらない値には `BigInt` を使う。エンジンの計算機能を AssemblyScript から次の形で呼ぶ。

| API | 意味 |
| --- | --- |
| `BigInt.fromInt(n)`、`BigInt.fromString(s)` | 整数または10進文字列から生成 |
| `n.toString()` | 10進文字列に変換。State に保存できる |
| `+`、`-`、`*`、`/`、`%` | 多倍長整数どうしの四則演算と剰余 |
| `==`、`!=`、`<`、`>`、`<=`、`>=` | 値の比較 |
| `n.pow(e)` | 非負整数乗 |
| `isPrime(n)` | 素数なら真 |
| `isSemiprime(n)` | 重複を含め素数2個の積なら真。計算量の上限に達して判定できなければ実行エラー |
| `gcd(a, b)` | 最大公約数 |

整数の入力は符号を含めて512文字まで。素数・半素数の判定は1024ビットまでで、1操作につき素数判定を1回分、半素数判定を127回分として合計128回分まで呼べる。札の列を十進数で読む [Digits](../rules/presets/prime/numbers.ts) や[素因数分解の式の検算](../rules/presets/prime/factors.ts)は AssemblyScript の実装例を参照。

### ルールの処理量（fuel）

1回のコールバックで最大300万 fuel、1操作を通して最大1,600万 fuel を使える。Wasm の命令とエンジンの組み込み機能は同じ枠を使う。組み込み機能は1回100 fuel を基本に、文字列の長さ、札の移動時の総枚数、シャッフルする山札の枚数などに応じて加算する。

試し対局の「fuel使用率」では、配札または直前の操作の合計と、関数1回の最大消費量をそれぞれの上限に対する割合で示す。例えば1回で150万fuelを使うと、ほかの処理がなくても関数1回の上限の50%を使う。画面表示は別に計測し、視点や入力が変わるたびに更新する。詳細には、最も多く消費した関数を `stock.onStart` のように配置名とイベント名で示す。ボタンや表示の関数は関数名で示す。

多倍長整数では10進文字列との変換、演算の種類、数の大きさに応じて加算する。例えば `gcd(a, b)` は互除法の各段階で、その時点の2数に対する `%` の演算分を消費する。同じ桁数でも、割り切れるまでの反復が多いほど消費が増える。素数・半素数判定には上記の回数制限と fuel の両方が適用される。判定中に上限を超えると実行エラーになり、操作の途中までの変更は取り消される。

### 乱数

`random(n: i32): i32` は0以上n未満の整数を一様に返す。`random(6) + 1` でサイコロを表せる。空でない手札から1枚捨てるなら `hand[random(hand.length)].move(discard)` と書ける。`n <= 0` は実行エラーとする。

乱数は `deck.shuffle()` とともにエンジンが管理する。判定の見送り・拒否・実行失敗では該当する処理の乱数消費も取り消す。画面の条件評価や数譜の生成では乱数を使えない。

### 変更を依頼する命令

| 命令 | エンジンの処理 |
| --- | --- |
| `card.move(destination)` | 札1枚を移動元から取り除き、指定した列の末尾に加える |
| `deck.shuffle()` | 山札をエンジンの乱数で並べ替え、結果を保存する |
| `accept(tag)` | 札を出す操作または独自操作を成立させ、変更を `onResolve` に引き継ぐ。タグは省略可 |
| `reject(reason)` | 札を出す操作または独自操作を拒否し、変更を破棄して同じ手番に戻す。理由は省略可 |
| `continueTurn()`、`nextTurn()`、`nextTurn(player)` | 手番の継続、次席、指定席を予約する。開局時の指定は先手を決める |
| `place(player)` | 上がった順に1位から順位を付け、以後の手番から外す。直後から `player.place` に順位が入り、`player.active` は偽になる |
| `disqualify(player)` | 参加中の席を失格にして以後の手番から外す。`player.disqualified` は真、`player.active` は偽になる。`onLeave` は呼ばれず、順位はルールが `finish` で指定する |
| `finish(places)` | 席番号順に渡した順位を検証して終局する。例として2人戦で `finish([2, 1])` は席1の勝ち、`finish([1, 1])` は同点 |
| `finishSeries()`、`finishSeries(places)` | `onGameEnd` で連戦を終了する。総合順位を指定する場合は `finish` と同じ形式で渡す |

### 判定と変更のタイミング

- `onPlay` では札の移動や共通関数の呼び出しを先に行い、最後に `return accept()` または `return reject()` で判定を終える。どちらの命令も札を動かさない。`return accept("foul")` で反則を表す場合も、罰札を引く処理はその前に `Penalty()` などで明示する。
- `onPlay` で判定せずに戻ると、共通関数で行った変更も含めてそのルールの変更を取り消し、次の `onPlay` に進む。全件見送りは拒否になる。[出す札の判定](rule-events.md#出す札の判定)に4通りの結果をまとめる。
- [独自操作の `onClick`](rule-events.md#独自操作の成立と拒否) は `return` だけでも関数末尾に到達しても成立する。`reject()` で拒否した場合、操作回数も消費しない。
- 共通関数は呼び出し元と同じ局面を参照し、同じ制限を受ける。操作条件の確認中は変更不可。各局の順位は `onResolve`、連戦の総合順位は `onGameEnd` で確定する。各関数を呼ぶ順序は[ルールの種類と実行順](rule-events.md#ルールの種類と実行順)を参照。

### イベントごとの権限

表の「状態」は State の書き込み、「乱数」は `random` と `deck.shuffle()`、「判定」は `accept` と `reject` を指す。参照は各イベントで利用できる情報に限る。

| 呼び出し元 | 参照 | 札移動 | 状態 | 乱数 | 手番指定 | 判定 | 順位・終了 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `onStart` | ○ | ○ | ○ | ○ | 先手 | — | — |
| `onTurnStart` | ○ | ○ | ○ | ○ | — | — | — |
| `onView` | ○ | — | — | — | — | — | — |
| `visible`、`enabled`、`value` などの画面の評価 | ○ | — | — | — | — | — | — |
| `onPlay` | ○ | ○ | ○ | ○ | ○ | ○ | — |
| `onClick` | ○ | ○ | ○ | ○ | ○ | ○ | — |
| `onTimeup` | ○ | ○ | ○ | ○ | 新手番のみ | — | — |
| `onLeave` | ○ | ○ | ○ | ○ | ○ | — | — |
| `onResolve` | ○ | ○ | ○ | ○ | ○ | — | `place`、`disqualify`、`finish` |
| `onGameEnd` | ○ | — | — | — | — | — | `finishSeries` |
| `notation` | 公開範囲内 | — | — | — | — | — | — |

`onView` だけが `show()` と `hide()` で札の表示を変更できる。時間切れに続く `onResolve` でも期限切れの手番を継続できない。履歴と終了済みの局はどのイベントでも読み取り専用。共通関数を経由しても権限は変わらない。

## 札の移動で守ること

1. 山札、場、捨て札と手札は移動の直後に詰め直す。`const c = deck[0]` で受け取った参照はその1枚を指す。移動後に同じ参照でもう1枚を取ることはできない。移動先から取り直した参照で次の移動ができる。
2. 1回の操作で同じ実物を複製できない。空の列への添字アクセス、無効な参照、許可されない移動、処理量超過では、その操作の途中までの変更をすべて取り消す。複数枚を動かしても記録と時計は1操作分。

## AssemblyScript で作る部品

以下は組み込みに含めない。必要なものだけをソース付きでプリセットに取り込み、編集・共有できるようにする。

| 部品 | 実装する内容 |
| --- | --- |
| 配札 | 配る回数と対象の席をループで決め、`deck[0].move(players[i])` |
| 捨て札からの補充 | `while (discard.length > 0) discard[0].move(deck)`。必要なら続けて `deck.shuffle()` |
| 場流し | `while (field.length > 0) field[0][0].move(discard)` |
| 選んだ札を渡す | `action.cards[0].move(players[action.int("target")])`。相手の条件もルールで検査 |
| 逆回り・パス休み | 方向と各席の休みを連想配列で保持し、次の席を計算して `nextTurn(players[i])` |
| 素数大富豪 | 進数、Xの宣言、素因数分解の式、57の判定、誤宣言の扱い。[共通の計算機能](#多倍長整数と計算)を利用できる |
| 普通の大富豪 | 組、階段、札の強さ、革命、8切り。必要な値を `fieldState` や `gameState` に記録する |
| 勝敗 | 残り手札や得点から順位を計算し、`finish` に渡す |

ゲームのルールは対局情報のすべてを参照できる。対局者・観戦者への表示は別に管理する。[ルールの参照範囲と画面への公開](rule-events.md#ルールの参照範囲と画面への公開)を参照。
