# プリセットが持つ設定

[イベントで組み立てる名前付きルール](rule-events.md)の一部。**プリセットは TOML（`.toml`）で記述する。** どの札を使い、どのルールをどの順で呼び、誰にどんな操作や情報を表示するかをまとめて保存・共有する。

[ダウトの例](../rules/presets/doubt/README.md)では、[プリセット](../rules/presets/doubt/preset.toml)と[ルール](../rules/presets/doubt/doubt.ts)を組み合わせて、伏せ札の公開と手番ごとの操作の切り替えを行う。

[標準の素数大富豪](../rules/presets/prime/README.md)では、[プリセット](../rules/presets/prime/preset.toml)の `onPlay` に枚数・大小の制約、特殊役、合成数出し、素数判定を順に並べている。

## TOMLプリセットを試す

1. ロビーの「ルールとプリセット」（`#/rules`）の一覧でバージョンを選び「開く」を押す。公式5種とダウト、最小構成を [プリセットのソース](../rules/presets/) と[カタログ](../frontend/src/rules/events/catalog.js)から組み立てる。
2. 「基本設定」でゲーム名、デッキとパラメータを調整する。「イベント」の一覧で実行のタイミングを選び、ルール名のドラッグ、上下キー、矢印ボタンのいずれかで実行順を変える。「ボタン・表示」は「手番の操作」か「状態の表示」の一覧から項目を選び、ラベル、条件関数、入力欄、Stateの表示先を決める。「コード」では TOML と各ファイルの AssemblyScript を直接編集できる。設定画面から TOML を書き直すとコメントと元の整形は失われる。残したい場合は先に書き出しておく。
3. 「試し対局を始める」でブラウザ内でビルドする。人数と配札番号を固定して異なる判定を比べられる。視点の切り替え、時間切れ、退出、最大64操作の巻き戻しとやり直しに対応する。
4. 「オンラインで遊ぶ」で招待制か公開か、手番の秒数を選び「部屋を作る」。招待リンクを共有し、参加者が準備完了になったらホストが開始する。操作の可否と結果はサーバーが検証する。終局後は同じ卓で手順を再生できる。
5. 「ファイル」の「この端末に下書き保存」は1組を保存する。一覧から下書きを開ける。「ファイル」から「一式を書き出す」でTOMLとソースをまとめたJSONを保存し、「ファイルを読み込む」で開ける。個別のTOMLと `.ts` も読み書きできる。ホストが自作卓を作成・変更した端末では直近5卓分の適用時のソースを再度開ける。
6. 「保存」は作品名、説明、TOML、配置したソースをまとめて公開する。公式や他の作者の作品は新規公開になる。自分の作品では旧版からでも同じ作品名で新版を追加できる。編集中に最新版が変わった場合は更新を止める。公開するのは最新10版で、各版に共有リンクが付く。待合室のホストは「プリセットを選ぶ」から適用できる。変更時は参加者の準備を解除する。

たとえば「素数大富豪」の [cut.ts](../rules/presets/prime/cut.ts) の `57` を別の数に変え、同じ配札で試す。出した人の新しい手番にする処理は [table.ts の Cut](../rules/presets/prime/table.ts) にある。特例を外すだけなら `[events]` の `onPlay` から `"cut"` を取り除く。

### 版の選択

- アプリ内の[プリセット一覧](http://localhost:8080/#/rules)では `rules.list` の履歴から選んだ版のIDを `#/rules/shared/<id>` に使い、編集時に `rules.get` でその版のソースを取得する。一覧にソースは含まれない。
- 公式のリンクは `#/rules/compose/<id>/<版>`。版の省略時は最新版を開く。素数大富豪系4種の v1 は誤宣言の札を手札で公開する前の構成で、[当時の配札と場の処理](../rules/presets/prime/v1/)を使う。v2 では手札に残る間もその札を公開する。普通の大富豪は v1 のみ。公式卓として対局できるのは現行版の既定構成で、旧版は非レートの自作卓として遊べる。
- [AssemblyScript の書き方](http://localhost:8080/#/guide/assemblyscript)は編集画面から別タブで開く。組み込みオブジェクトと各関数の詳細は[組み込み API](rule-api.md)も参照。

### 記述と実行の範囲

- `[[rules]]` の `id` は英字か下線で始まる英数字・下線。例として `id = "stock"` の実装は `stock.ts` に書く。`rule` と `version` は名前と版の記録で、外部からソースを自動取得しない。各イベント・ボタン・共通関数は `export function` で定義する。
- 任意の `[bot]` で `source = "strategy"` と指定すると、ルールとは別の `strategy.ts` を[自動選択用の戦略](bot.md#プリセットに戦略を同梱する)として同梱する。配布中の全プリセットに指定があり、複製した後も試し対局の「botに1手任せる」で確認できる。
- `[bot]` の任意の `simulation` は、仮の配札で公開情報を復元する方法を指定する。`"numbers"` は素数大富豪系のドロー済み・誤宣言した札、`"classic"` は普通の大富豪の階段・場の強さに対応する。どちらも革命とパスを復元する。実際の卓の状態や操作の判定には影響しない。
- 各関数の呼び出しごとに Wasm のインスタンスを作る。次の呼び出しに値を残すときは [State](rule-api.md#設定と状態) を使う。読み取り専用の評価中に札を動かすと実行エラーになる。
- 入力欄は `cards`、`player`、`integer`、`checkbox`、`select` と1段の `repeat`。選択肢は整数の配列、または `options = { fn = "Choices" }` とし、`Choices(): i32[]` を用意する。条件関数の提供元を指定する場合は `enabled = { rule = "stock", fn = "CanDraw" }` と書く。
- 人数は2〜16人、デッキ全体で最大864枚。1局2048操作、1連戦32局まで。時間切れや退出でルールが異常終了すると、途中の変更を破棄して手番を進める。手番外の退出では手番を維持する。この復旧時に残り1人以下になるか操作上限に達したら、順位が未確定の参加者を同順位として退出者より上に置き、連戦を終了する。
- 公式卓はサーバーに同梱した版で対局する。編集済み・公開作品から作った卓は非レート戦で、botも参加できる。対局履歴には順位を残す。素数大富豪系の公式卓は通常の図鑑登録、自作卓で `[book]` の `type = "decimal"` を指定すると本人の成立した十進数の出し札を自己申告として扱う。ダウトなどでは省略する。
- 手札の順序・サイズとショートカットは端末の対局設定に従う。数字や絵札キーで同じ札を順に選び、Backspace で末尾を外す。Esc で選び直し、Ctrl / ⌘ + Z で取り消し、Shift を加えてやり直す。既定では Enter で入力中の操作を確定し、D は `draw`、P は `pass` に対応する。

開発時は `mise run --skip-tools wasm` に続けて `node frontend/scripts/event-presets.mjs` で、各プリセットと独自操作を検証できる。

## 設定一覧

| 項目 | プリセットに保存する内容 | 例 |
| --- | --- | --- |
| 名前 | 待合室や編集画面で選ぶときの表示名 | 普通の大富豪（7渡しあり） |
| [デッキ構成](rule-events.md#デッキ構成) | デッキ数、人数に応じた組数、マーク・数字ごとの枚数、Xの枚数 | 4人ごとに1組、Xは1組に1枚 |
| ルールの配置 | 採用する名前付きルール、使う版、ファイル名 | 同じルールを2か所に置く場合もファイル名で区別する |
| [イベントごとの実行順](rule-events.md#ルールの種類と実行順) | 各イベントで呼ぶルールのファイル名（拡張子なし）を順に並べたもの | `onPlay` で枚数制限 → 57特例 → 合成数判定 → 素数判定 |
| [共通関数](rule-events.md#プリセットの共通関数) | 関数名ごとに選んだ実装と、その提供元の配置 | `Penalty` に「出した枚数だけ引く」を割り当てる |
| [札の公開範囲](rule-events.md#ルールの参照範囲と画面への公開) | 閲覧者ごとに札の表裏を決める `onView` と、既知情報を管理するルールの組み合わせ | ダウトで宣言だけを見せる、順番が分かる山札を表にする |
| パラメータ | ルールが宣言した設定項目に対して選んだ値 | 初期手札11枚、進数10、合成数出し有効 |
| 操作 | 共通の「出す」と追加操作、ボタンのラベル、実行条件、回数制限、対応する関数 | 「1枚引く」を手番に1回まで使える |
| [入力欄](rule-api.md#操作の入力) | 操作ごとに必要な入力の名前、種類、順序、条件、選択肢、範囲 | 「出す」に因数の底・指数を繰り返し入力する欄を付ける |
| [テキスト表示](#テキスト表示) | 表示位置、ラベル、表示条件、State の参照先または値を計算する関数 | 革命中の表示、場の合計、各席の得点 |
| [UIグループ](#7渡しのときだけ操作を切り替える) | まとめて表示する操作とテキスト、表示条件、表示順 | 通常の「出す」「パス」と、7渡し中の案内と「札を渡す」を切り替える |
| [数譜の表記](rule-notation.md#テキスト数譜の生成) | 操作ごとに任意で指定する数譜生成関数。省略した操作は自動表記 | 7渡しを `G(3,Bob)` と書く |

名前付きルールは AssemblyScript の関数を提供する。パラメータや操作の宣言はプリセットに書く。

## プリセットの記述例

「21取り」の構成例。ここでは配札・判定・得点集計を提供するルールと、場流しなどの共通関数を提供するルールを組み合わせる。ルール名と版は例示用。

```toml
name = "21取り"

[deck]
copies = 1
jokers = 0

[[rules]]
id = "game"
rule = "21取りの進行"
version = "v1"

[[rules]]
id = "common"
rule = "共通処理"
version = "v1"

[events]
onStart = ["game"]
onPlay = ["game"]
onResolve = ["game"]

[functions]
ClearField = "common"
ReadInt = "common"

[params]
target = 21
winningPoints = 2

[[actions]]
id = "play"
type = "button"
label = "出す"

[[displays]]
id = "sum"
type = "text"
position = "field"
label = "場の合計"
value = { state = "fieldState", key = "sum" }
```

`[deck]` の例はXを含まない1組。`[[rules]]` の `id` は拡張子を除いたファイル名（例 `cut.ts` なら `cut`）。`[events]` の配列には呼び出す順に `id` を並べる。`[functions]` は共通関数名を提供元の `id` に対応させる。`[params]` の値は、たとえば `params.int("target")` で読める。

組数を固定する場合は `copies = 1`、4人ごとに1組にする場合は `copies = { playersPerCopy = 4 }` と書く。後者は人数を4で割って切り上げる。同じ表に `minCardsPerPlayer = 11` を加えると、全体で人数×11枚に足りるまで組数を増やす。`jokers` は1組ごとのXの枚数。通常の札は各1枚で、同じ `[deck]` に `cards = { As = 0, 7h = 2 }` と書けばスペードのAを除き、ハートの7を2枚にできる。

画面の設定には次の3種類のテーブル配列を使う。各要素の `id` を参照して組み合わせる。

| TOML | 設定するもの |
| --- | --- |
| `[[actions]]` | ボタンと実行する処理。`[[actions.inputs]]` で直前の操作に入力欄を追加する |
| `[[displays]]` | 対局画面に表示するテキスト。State の値を直接表示する場合もここに書く |
| `[[groups]]` | 複数の操作とテキストをまとめて切り替える条件 |

## ルールの組み合わせ

- **イベント**は `onStart`、`onTurnStart`、`onPlay`、`onTimeup`、`OnLeave`、`onResolve`、`onGameEnd`、`onView` ごとに実行順を設定する。`onPlay` は最初の受理・拒否で終了する。ボタンの表示順を変えても判定順は変わらない。
- **連戦**の終了条件や総合順位の決め方は [`onGameEnd` のルール](rule-events.md#連戦)で選ぶ。たとえば「3局の合計点で決着」と「2勝先取」を差し替えられる。
- **共通関数**は名前ごとに1つの実装を選び、ルールから明示的に呼ぶ。プリセットのコンパイル時に名前の重複、実装の不足、型の不一致を検出する。
- **パラメータ**はプリセットの `[params]` に指定し、各ルールから同じキーで読む。編集画面では整数、真偽値、文字列を追加できる。

## 操作と画面

「出す」は各プリセットに必ず用意し、実行すると `onPlay` を呼ぶ。追加操作は `onClick` で指定した関数を呼ぶ。操作IDはプリセット内で一意にする。

| 設定 | 意味 |
| --- | --- |
| `id`、`name` | グループ・操作・テキストを識別するID、ルールが入力を読むときの欄名 |
| `type` | ボタン `button`、手札 `cards`、相手の席 `player`、整数 `integer`、選択肢 `select`、チェック欄 `checkbox`、繰り返し `repeat`、表示用の文字列 `text` |
| `label` | ボタン・入力欄・テキストに表示する文字列 |
| `position`、`value` | テキストの表示位置とラベルに添える値 |
| `visible` | グループ、操作、入力欄、テキストを表示する条件。グループを隠すと中の操作も使えない |
| `enabled` | 表示したまま操作を有効・無効にする条件。たとえば `turnState["drawn"] != "1"` の間だけ「1枚引く」を押せる |
| `required` | 表示中の入力欄を必須とする条件。非表示の欄は入力不要 |
| `min`、`max`、`options` | 選択枚数や整数の範囲、選べる候補 |
| `inputs`、`fields` | 操作の入力欄と、[繰り返し入力](rule-events.md#繰り返し入力と合成数出し)の1行分の欄 |
| `onClick` | 追加操作を実行するときに呼ぶ関数。[処理中の拒否](rule-events.md#独自操作の成立と拒否)もできる |
| `notation` | 操作の確定後に数譜の本文を返す読み取り専用の関数 |
| 回数制限 | `perTurn = 1` で手番に1回、省略で制限なし。成立した操作だけを数える |

`visible`、`enabled`、`required`、`label`、`value`、`min`、`max`、`options` は固定値または AssemblyScript の関数で指定できる。固定値は `label = "出す"` のように書き、計算する値は `label = { fn = "GetLabel" }` のように関数名を指定する。`onClick` と `notation` は常に関数名を取るので直接文字列で書く。

たとえば場にXがあれば宣言値を尋ねるには、対象の `[[actions]]` の下に次の欄を追加する。

```toml
[[actions.inputs]]
name = "jokerValue"
type = "integer"
label = "Xを何として扱いますか？"
min = 0
max = 13
visible = { fn = "HasJoker" }
required = true
```

札を選ぶ欄では[札ごとの宣言値](rule-api.md#札の宣言値)も設定できる。たとえば標準の素数大富豪では、複数枚で出すXごとに0〜13の宣言を求める。宣言を付けられる札、必須条件、範囲はプリセットごとに変えられる。

札欄の `declaration = { rank = 14, min = 0, max = 13, required = true }` は、その欄にあるすべてのXに宣言を求める。`declaration` 内の `visible` が偽なら宣言は付けられず、必須条件も適用しない。たとえば[素数大富豪の設定](../rules/presets/prime/preset.toml)では左辺のXが1枚でも、因数の行を追加すると宣言欄が現れる。

局面や入力が変わると、画面の条件を読み取り専用で再評価する。入力途中は `form`、操作の実行時は `action` から値を読む。通信対局ではサーバーが送信された入力で条件を再確認する。非表示・無効の操作は直接送信しても実行できない。

### テキスト表示

`[[displays]]` に `type = "text"` と表示位置を指定する。ラベルだけなら `value` は省略できる。閲覧者ごとに `visible` を評価し、表示する項目のラベルと値だけを画面に送る。State の中身が自動で公開されることはない。以下は独立した表示設定の例。

```toml
[[displays]]
id = "revolution"
type = "text"
position = "field"
label = "革命中"
visible = { fn = "IsRevolution" }

[[displays]]
id = "sum"
type = "text"
position = "field"
label = "場の合計"
value = { state = "fieldState", key = "sum" }

[[displays]]
id = "point"
type = "text"
position = "player"
label = "得点"
visible = { fn = "CanSeePoint" }
value = { fn = "GetPoint" }
```

| `position` | 表示位置 |
| --- | --- |
| `game` | 対局画面の上部 |
| `field` | 場札の周辺 |
| `player` | 各プレイヤーの名前の横。席ごとに評価する |
| `hand` | 自分の手札の周辺 |
| `actions` | 操作ボタンの周辺 |

場の合計は `fieldState["sum"]` をそのまま表示するのでコードは不要。未設定なら空文字になる。単位を付ける、複数の値を合計する、未設定時に0を表示するなどの処理には文字列を返す関数を使う。

`position = "player"` では表示対象の席が引数に渡る。`viewer.player` は画面を見ている人を指す。次の例では各自が自分の得点だけを見られる。全員の得点を表示する場合は `visible` を省略すればよい。

```ts
export function IsRevolution(): bool {
  return gameState["revolution"] == "1"
}

export function CanSeePoint(player: Player): bool {
  const me = viewer.player
  return me != null && me.seat == player.seat
}

export function GetPoint(player: Player): string {
  const point = player.state["point"]
  return (point == "" ? "0" : point) + "点"
}
```

各席の値を直接表示する場合は `value = { state = "playerState", key = "point" }` と書く。`position = "player"` のこの指定は、各表示対象の `player.state["point"]` を読む。AssemblyScript 内の `playerState` は引き続き手番の人を指す。

### 7渡しのときだけ操作を切り替える

各グループの `actions` と `displays` に表示したいIDを順に並べる。グループが表示されているときだけ、各部品の表示条件を評価する。グループに属さない部品は個別の条件だけで表示を決める。次の抜粋では登録済みの「出す」と「パス」を `play`、`pass` で参照する。

```toml
[[groups]]
id = "normal"
visible = { fn = "IsNormal" }
actions = ["play", "pass"]

[[groups]]
id = "giving"
visible = { fn = "IsGiving" }
actions = ["give7"]
displays = ["giveHint"]

[[displays]]
id = "giveHint"
type = "text"
position = "actions"
label = "渡す札を1枚と、渡す相手を選んでください"

[[actions]]
id = "give7"
type = "button"
label = "札を渡す"
enabled = { fn = "CanGive" }
onClick = "Give"
notation = "GiveNotation"

[[actions.inputs]]
name = "cards"
type = "cards"
label = "渡す札"
min = 1
max = 1

[[actions.inputs]]
name = "target"
type = "player"
label = "渡す相手"
required = true
```

1. この例では7を出した後、渡せる札と相手がいるときに `turnState["give7"] = "1"` と `continueTurn()` を実行して受理する。場が流れても同じ手番なら渡し待ちの状態が残る。
2. `IsGiving` はこの値が `"1"` のとき、`IsNormal` は空文字のときに真を返す。「出す」「パス」が隠れ、渡す札と相手を選ぶ欄が現れる。
3. `CanGive` は `form.cards.length == 1 && form.has("target")` を返す。札と相手を選ぶ欄は最初から使え、両方を選ぶと「札を渡す」を押せる。
4. `Give` が `action.cards[0].move(players[action.int("target")])` で札を渡し、待ち状態を解除して `nextTurn()` を呼ぶ。
5. 操作が確定したら [`GiveNotation`](rule-notation.md#独自の書き方を指定するとき) で数譜に渡した札と相手を表示する。

## プリセットと別に管理するもの

| 管理する場所 | 内容 |
| --- | --- |
| 部屋・部屋テンプレート | 参加人数、持ち時間、部屋の公開範囲、レートの有無、卓ごとの設定値の上書き |
| 対局中の状態 | 実際の配札や山札の順、場、手番、時計、操作済みの回数、連想配列の現在値、順位 |
| 連戦の記録 | 終了した局の配列 `games`、連戦の終了と総合順位 |
| 入力中の画面 | `form` にある選択途中の札や相手、現在の表示・有効条件の評価結果 |
| [対局記録](rule-notation.md#対局記録に保存するもの) | 対局開始時に確定した設定、初期局面、実際の操作とその結果 |

たとえば7渡しのプリセットを共有すると、渡す相手を尋ねる条件と操作が引き継がれる。誰が渡し待ちか、今どの札を選んでいるかは引き継がれない。
