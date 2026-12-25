# 運用・開発ガイド

起動と停止は [README](../README.md) を参照してください。

## 構成と保存先

| 部分 | 入口 | 担当 |
| --- | --- | --- |
| UI | `frontend/src/App.svelte` | Svelte 5、TypeScript、ハッシュルーティング。共通の通信・環境設定は `app.ts` と `preferences.ts` |
| HTTP と WebSocket | `backend/src/transport.rs` | Axum。セッションは `auth.rs`、機能ごとの振り分けは `main.rs` |
| 対局 | `backend/src/play/` | 待合室、時計、bot、手番、公開範囲に応じた情報の切り分け、リプレイ |
| ルール | `engine/src/`、`rules/` | Rust の対局状態と探索、AssemblyScript の公式ルール、Wasm の実行と検証 |
| コンパイル | `rules/compiler/server.mjs`、`backend/src/compiler.rs` | 自作ルールとbotのビルド、検証、ビルドIDの発行 |
| 数の計算 | `math/src/` | Rust。サーバーとブラウザの Web Worker で共用。大きな数は文字列で通信 |
| 学習・対面 | `backend/src/learning.rs`、`frontend/src/numbers/` | デイリー、詰め、対局支援とミラーリング |
| 大会・コミュニティ | `backend/src/events.rs`、`social.rs` | 組み合わせ、進行、クラブ、フォロー、通知、フィードバック |
| 図鑑・成績 | `backend/src/stats/` | 出会い、実績、レート、統計と公開範囲 |
| 保存 | `backend/src/storage.rs` | Compose は PostgreSQL 16。単体起動で `DATABASE_URL` がない場合はローカルファイル |

### PostgreSQL での保存と初期化

起動時に復元する卓は待合室と未終局の卓だけです。一時停止中や通信対局の卓も含みます。接続状況、bot の処理、一時ビルドはプロセス内で管理します。アカウントやセッション、終局済みの卓、履歴は操作ごとに DB から取得します。

- [テーブル定義](../backend/src/storage/schema.sql) の `qk_rooms` はエンジンの状態を卓ごとに保持します。チャットと招待は別テーブルで管理します。`qk_matches`、`qk_results`、`qk_hands` は対局、順位・レート変動、数を出した手をそれぞれ記録します。対局の確定順は `qk_matches.seq` で管理します。
- 図鑑の出会いは `qk_encounters` に追記します。図鑑・成績・ランキングは SQL で集計します。手順検索は対象のリプレイを最大8卓ずつ読み、要求者が閲覧できるか判定します。対局履歴は公開範囲と絞り込み条件を適用した後に最大100局を返します。同じ条件と並び順で末尾の対局 ID を `before` に指定すると、その続きが取れます。
- 図鑑の一覧は `stats.book` の `view: summary` で集計と先頭36件、`view: page` で絞り込み後の36件を取得します。サイト全体の図鑑は匿名集計をメモリーで共有し、実戦の記録が増えたときやゲストの記録を引き継いだときに更新します。数ごとの個人記録は `stats.detail` の `offset` を使って50件ずつ取得します。
- 成績・戦術のうち、サイト全体で期間・ルール・対局種別・人数を指定しない集計は次の対局結果が確定するまで共有します。閲覧者の勝利数は各リクエストで取得します。
- 夜空は全種類の数について描画用の項目を取得します。図鑑の `view` を省略した場合の応答、履歴の書き出し、レート推移や該当手数順の表示は対象の件数に応じて通信量が増えます。
- サーバーは書き込み用に1接続、読み取り用に4接続を使います。対局中の読み取りに接続を残すため、`stats.*` の同時実行は2件までです。更新は書き込みロックを取り、セッションの再確認から変更行の保存までを1トランザクションで実行します。終局時は対局結果、レート、大会結果、通知も一緒に確定し、その後で常駐する卓とクライアントへ反映します。

対局中の着手・チャットは、最後に開いた卓、手番通知、ロビーのうち更新が必要な接続にだけ `changed` と `play` を送ります。終局や通知の取りこぼしでは `play` を省略し、表示中の情報を再取得します。詳細は [WebSocket の仕様](openapi.yaml) を参照してください。

同じ DB につき対局サーバーは1プロセスです。DB 接続を失うとプロセスは終了し、Compose の再起動後に最後の確定状態から再開します。**停止中も手番の期限は経過します。** レート戦や大会の開催中は更新を避けてください。

リリース時の基準は [schema.sql](../backend/src/storage/schema.sql) の v1 です。初回は空のスキーマにテーブルを作り、`qk_schema` に `format = 'QK++/postgres'` と `version = 1` を記録します。開発中にも同じ版番号を使ったため、保存形式の識別子も照合します。未対応の保存形式や将来の版を検出した場合は起動を中止します。

### 開発版からの切り替え

開発中のデータは自動移行しません。バックアップを確保してから、新しい保存先で開始してください。版番号の書き換えは行わないでください。

- Compose では以前のプロジェクトを停止し、未使用の名前で `docker compose -p qkpp-release up -d --build` を実行します。以後も同じ `-p qkpp-release` を指定します。以前のボリュームは残ります。
- PostgreSQL を別途用意する場合は、`DATABASE_URL` に空の DB を指定してください。
- `DATABASE_URL` が未設定の場合は開発用 JSON ファイルを使います。既定は `data/qk.json` です。以前のファイルは退避するか、`QK_DATA=data/qk-release.json` のように未使用のパスを指定してください。JSON と PostgreSQL の間の自動変換はありません。
- ブラウザのゲスト設定、履歴、下書きなどは `qk.v1.` で始まるキーに保存します。開発中のキーは読み書きしません。版情報のないプリセット一式や配置リンクも対象外です。必要な自作ソースは切り替え前に個別の TOML と `.ts` に書き出してください。

### リリース後に保存形式を変更する手順

[storage.rs](../backend/src/storage.rs) の移行処理は保存先ごとに管理します。配布済みの v1 と適用済みの移行処理は固定します。各リストの先頭が v1 から v2、次が v2 から v3 への変換です。最新版は移行数に1を足した値です。

- PostgreSQL は `SQL_MIGRATIONS` の末尾に差分 SQL を追加します。初回作成時も v1 から順に適用します。JSON 列の変換も含め、初期化、移行、版番号の更新、進行中の卓の読み込みを1トランザクションで行います。失敗するとロールバックします。
- 開発用 JSON は `format` が `QK++/snapshot` で、`version` と `data` を持ちます。`FILE_MIGRATIONS` に `data` の変換関数を追加します。起動時にメモリー上で移行してから型に沿って読み込み、次の保存が成功したときに一時ファイルで置き換えます。
- 両方に保存するデータを変更したら、両経路で更新前のデータを読み込むテストを追加します。卓の保存形式、Wasm の SDK、作品の公開版はそれぞれ独立しています。[対局の実行経路](engine-notes.md#対局の実行経路)も確認してください。
- ブラウザのデータを変更するときは、[storageKey](../frontend/src/app.ts) の版ごとに読み取り先を分け、必要なデータを変換して新しいキーに保存します。別のタブで使われている古いキーは上書きしません。

## Compose を使う場合

`compose.yaml` は Nginx のみをホストへ公開します。DB は TCP 接続を無効にしており、バックエンドとの共有ボリューム上の Unix ソケット経由で認証なしのローカル接続を許可しています。ほかのコンテナからソケットやデータボリュームを参照できないようにしてください。

| 環境変数 | 既定値 | 使い方 |
| --- | --- | --- |
| `QK_LISTEN` | `127.0.0.1` | フロントを公開するホスト側のIPアドレス |
| `QK_PORT` | `8080` | フロントのホスト側ポート |
| `QK_ADMIN_ID` | 空 | フィードバックの閲覧と初期データのシードができる登録者の内部ID。プロフィールの「アカウント」→「アカウントの内部ID」からコピー |
| `QK_SECURE_COOKIE` | `0` | HTTPS で運用する場合は `1`。HTTP での検証時は `0` |

設定はローカルの `.env` などで管理し、変更後は同じ Compose プロジェクトで `docker compose up -d` を実行します。リポジトリには設定、DBやバックアップを含めないでください。セッションは HttpOnly の Cookie で保持され、同じホスト名ならポートが違っても共有されます。テストと実運用はホスト名やブラウザプロファイルを分けてください。

### 初期データのシード

管理者が「ユーザー」→「初期データ」（`#/user/admin`）で「初期データをシード」を押すと、次の5人で対局します。

| ユーザーID | alpha | beta | gamma | delta | epsilon |
| --- | --- | --- | --- | --- | --- |
| 手を選ぶ公式bot | 入門 | 初級 | 中級 | 上級 | 達人 |

未登録のIDには、表示名をIDと同じにしたログイン情報のないユーザーを作成します。既存の登録者は表示名、ログイン情報、設定を維持し、その人の履歴とレートに対局が加わります。利用停止中の人がいる場合は実行できません。

素数大富豪、初心者向け、合成数大富豪、半素数大富豪、普通の大富豪の各公式プリセットで、2人戦を全10組で1局ずつ、5人戦を1局ずつ行います。合計55局、各人25局の公開レート戦です。配札と手の選択に使う乱数は再現できるよう固定しています。数譜やレート、図鑑、実績は通常の終局処理で記録し、サイト全体の新種発見やランキングにも反映します。

生成中はタブを閉じてもサーバーで処理が続きます。再度タブを開くと進捗を確認できます。保存時にも管理者のセッションと参加者を確認し、新規ユーザーと全局の記録を一括で保存します。ログアウトやサーバーの停止で保存できなかった場合は再実行してください。同じ組み合わせ・ルールのシード対局は、再起動後も重複しません。

### メール確認と外部ログイン

認証設定は対局サーバーだけに渡します。単体起動では作業ディレクトリの `.env` からも下表の値を読み、プロセスの環境変数を優先します。DB 接続先をこの読み込みで変更することはありません。秘密情報をフロントのビルドに渡さないでください。

| 設定 | 値 |
| --- | --- |
| `QK_ORIGIN` | 外部認証の公開元。例は `https://qk.ramdos.net`。末尾のスラッシュは省略。HTTP は localhost とループバックのみ |
| `QK_RESEND_API_KEY` と `QK_MAIL_FROM` | [Resend](https://resend.com/api-keys) の送信専用キーと確認済みドメインの送信元。例は `"QK++ <noreply@qk.ramdos.net>"` |
| `QK_GOOGLE_CLIENT_ID` と `QK_GOOGLE_CLIENT_SECRET` | [Google](https://console.cloud.google.com/auth/clients) のウェブアプリ用クライアント。戻り先は `https://qk.ramdos.net/api/auth/google/callback` |
| `QK_X_CLIENT_ID` と `QK_X_CLIENT_SECRET` | [X](https://console.x.com/) の OAuth 2.0 機密クライアント。戻り先は `https://qk.ramdos.net/api/auth/x/callback` |

本番は HTTPS で運用し、環境変数 `QK_SECURE_COOKIE=1` を設定してください。外部サービスごとに両方の値を空にすると無効になり、片方だけだと起動を中止します。公開前に Resend の設定と実際の受信を確認してください。

Resend 未設定のリリースビルドでは、メールによる新規登録とアドレス変更、パスワード再設定、通知は無効です。既存のパスワードでのログインと、アドレスを変えずに行うパスワード変更は利用できます。デバッグビルドではローカル開発用に未確認のアドレスで登録できます。この場合は登録結果からアドレスの使用状況が分かるため、公開しないでください。

外部サービスには `QK_ORIGIN` に各コールバックのパスを付けた URL を完全一致で登録します。ローカルの開発用クライアントなら Compose は `http://localhost:8080`、mise は `http://127.0.0.1:5173` に置き換えます。上流プロキシでもコールバックのクエリ文字列をログに残さないでください。

認可コード方式で PKCE（S256）を使い、5分以内に同じブラウザで完了します。[Google の仕様](https://developers.google.com/identity/openid-connect/openid-connect)に合わせて `openid email` を要求します。メールアドレスは保存・照合せず、署名、発行元、宛先、期限、nonce を検証した ID トークンの `sub` を使います。X は `tweet.read users.read` で `GET /2/users/me` の ID を取得します。外部の識別子は非公開で、認可コードやアクセストークンは永続化しません。

メールでのログイン時は、該当するアカウントがなくても同じ設定で Argon2 の照合を行い、パスワードが違う場合と同じエラーを返します。Resend 設定時の登録とアドレス変更では、送信したブラウザで確認コードを検証してからメールアドレスの重複を調べます。

パスワード再設定の送信要求では、入力形式・回数制限・セッションを確認し、宛先の検索、コード発行、送信はバックグラウンドで行います。確認済みのアドレスだけに送信します。受付結果は登録状況やコードの保存枠、配信結果に依存しません。再設定時はコードを照合してからアカウントを検索し、発行時のユーザー、アドレス、パスワードが現在も一致することを確認します。

メールの確認コードは10分で失効し、5回の入力失敗または照合成功で無効になります。コードのハッシュと認証途中の状態はサーバーのメモリーにあるため、再起動した場合は再度要求してください。パスワード変更・連携の変更・退会時の通知は保存後に送信し、配信失敗時の自動再送はありません。

v1 から v2 への更新では、[PostgreSQL](../backend/src/storage/auth_v2.sql) と開発用 JSON の両方で旧 traQ 識別子と対象セッションを削除します。対局履歴の参照は維持し、他のログイン方法には移しません。既存のメール登録者はログイン後にアカウント画面からアドレスを確認してください。

### 計算枠と待ち時間

[計算枠](../backend/src/compute.rs)はサーバー全体で実行4件・待機8件、同じ利用者IDでは複数の接続を合わせて実行2件・待機2件までです。DBのスナップショットを取得する前に枠を確保します。空きができたら、その枠を使える要求のうち最も早く並んだものを実行します。待機列が満員のときや3秒待っても枠を確保できないときは、操作を開始せずに `compute_busy` を返します。3秒の制限は計算枠を待つ時間に適用します。実行中の計算は終了するまで枠を保持します。

- 対象は `trial.run`、`play.review`、`play.estimates`、`play.decisions`、`learn.verify` と `learn.move` の受付、統計の集計（`stats.book`、`stats.detail`、`stats.history`、`stats.leaders`、`stats.numbers`、`stats.replies`）です。PostgreSQLでは `stats.profile` と `stats.awards` も対象とし、対局用の読み取り接続を確保するため統計全体で同時に2件までとします。
- 通常の着手、`trial.close`、`learn.poll` は計算枠を使いません。受付後の詰め探索、対局中のbot、コンパイルはそれぞれ独立した枠で実行します。
- プリセットのbot連戦比較では `trial.run` が `compute_busy` を返したときだけ、同じ接続・同じ卓で250、500、1,000ミリ秒後に順次再試行します。連戦の中止、接続の変更、その他のエラーで再送を止めます。

### 自作ルールとbotのビルド

ブラウザは `rules.build` で TOML と配置した AssemblyScript（JSONで160KiB・32ファイルまで）、または単体のbotソース（96KiBまで）を送ります。対局サーバーはセッションと入力を確認し、DBのロックを解放してから専用サービスに渡します。ビルドは全体で同時に1件、1分間に利用者ごとに45件、IPごとに90件までです。混雑時は再試行してください。

Compose の `compiler` はネットワークを無効にし、非特権ユーザーで動きます。対局サーバーとの通信には専用ボリュームの `/run/qk-compiler/compiler.sock` だけを使います。DBや認証情報は渡しません。ルートファイルシステムは読み取り専用で、CPU 1コア分、メモリ512MiB、プロセス数64を上限とします。ビルドごとに空の環境変数で子プロセスを起動し、10秒で強制終了します。コンパイラの引数とSDKは固定し、ソースの読み込みと出力はメモリ上で行います。生成物は Node.js の版、依存関係のロックファイル、コンパイル処理、SDK、入力から計算した SHA-256 をキーに最大64件、10分間キャッシュします。

対局サーバーは Wasm を検証して本人用のビルドIDを返します。一時ビルドはメモリ上に最大30分、1人12件・全体96件まで保持します。期限切れや再起動後はソースから再ビルドできます。リクエスト本文や診断結果には非公開のソースを含むため、ログに記録しないでください。

公開時には `rules.save` でビルドIDを指定し、対応するソース・生成物・ハッシュを同じ版に保存します。`rules.get` で取得した公開版のビルドIDはその版の公開中だけ利用できます。卓とテンプレートには生成物とハッシュが残り、公開の取り消しやコンパイラの停止後も使えます。botの公開には `botTarget` で公式プリセットのキーか公開プリセットの版IDを、`botLevel` でSDKに渡す固定値を指定します。卓では `policy.official` で公式botのID、`policy.buildId` で公開botの版IDか本人用ビルドIDを選びます。実行時のメモリや処理量の制限はすべての卓で有効です。

### 外部からアクセスする場合

- TLS を終端するリバースプロキシを用意し、サイトのルートに配信します。ブラウザに見える Host を維持し、`/api/ws` の Upgrade と長時間接続を許可してください。対面ツールのオフライン起動や通知には localhost または HTTPS が必要です。
- [Nginx](../deploy/nginx.conf) と [Vite](../frontend/vite.config.ts) は CSP の `frame-ancestors 'none'` と `X-Frame-Options: DENY` で、同一オリジンを含むすべてのフレームへの埋め込みを拒否します。前段のプロキシでも両ヘッダーを維持してください。
- CSP は同一オリジンを基本とし、数の判定用の Wasm、QR コードやプレビュー用の `data:`・`blob:` 画像、スタイル属性を許可します。Nginx は公開ホストとポートを使って WebSocket の接続先も明示します。Vite の開発時のみ、ホットリロード用にインラインの `style` 要素を許可します。
- Service Worker は HTML や Worker スクリプトの応答ヘッダーも保存します。ヘッダーだけの変更も反映するため、[オフラインキャッシュのバージョン](../frontend/scripts/offline.mjs)の計算には Nginx と Vite の設定も含めています。
- Nginx はバックエンドへ `X-Real-IP` を上書きして渡します。前段がプロキシのときは、そのアドレスが全員に使われると認証の回数制限を共有します。アクセス元ごとに制御する場合は信頼するプロキシを限定して実際の接続元を復元してください。
- 公開前にアカウントの扱い、データ保持期間や問い合わせ窓口を決めてください。ブラウザ通知はサイトを開いている間に利用でき、閉じていた期間の通知は次の接続時にサイト内で確認できます。
- 対局記録や公開作品、自由記述、バックアップの取り扱いに注意してください。退会しても対局や発見は匿名化した形で残ります。招待リンクや限定リプレイのURLは、受け取った人が再共有できます。

### バックアップの復元を試す

空の**別プロジェクト**へ、信頼できるバックアップを読み込みます。下記の `qkpp-restore` が未使用であることと、`8081` が空いていることを確認してください。既存データがある場合は新しい名前を使います。

```sh
docker compose -p qkpp-restore up -d --wait db
docker compose -p qkpp-restore exec -T db pg_restore -U qkpp -d qkpp --exit-on-error --single-transaction --no-owner < /path/to/qkpp.dump
QK_PORT=8081 docker compose -p qkpp-restore up -d --build
```

専用ブラウザプロファイルで、保存済みの図鑑、リプレイや待合室を開いて確認します。作業後は `docker compose -p qkpp-restore down` で停止できます。バックアップにも認証情報や非公開の手札が含まれます。

## 開発用の単体起動

`mise run --skip-tools dev` でコンパイラ、API、Vite を並行して起動します。別々に起動する場合は `mise run --skip-tools compiler`、`mise run --skip-tools api`、`mise run --skip-tools ui` を使います。コンパイラやSDKを編集したらコンパイラを再起動してください。単体起動にはコンテナの隔離やリソース制限がないため、ローカル開発に使います。

| 環境変数 | 既定値 | 対象 |
| --- | --- | --- |
| `QK_BIND` | `127.0.0.1:34157` | API の待ち受け先 |
| `QK_BACKEND` | `http://127.0.0.1:34157` | Vite の API 転送先 |
| `DATABASE_URL` | 未設定 | PostgreSQL の接続文字列。サーバーはローカルの非TLS接続を想定 |
| `QK_COMPILER_SOCKET` | `data/compiler.sock` | API とコンパイラが共有する Unix ソケット。両方に同じパスを指定 |
| `QK_DATA` | `data/qk.json` | DB が未指定の場合の開発用ファイル |
| `QK_ORIGIN` | リクエストの Host に一致する HTTP / HTTPS | ブラウザの Origin を固定する場合の値。末尾のスラッシュなし |
| `QK_BEHIND_PROXY` | 未設定 | 信頼するプロキシからのみ接続を受ける場合、`1` で `X-Real-IP` を使用 |

`POST /api/session` でセッションを取得してから `/api/ws` に接続します。要求は `{"id":1,"op":"play.lobby","data":{}}` の形式で、応答は同じ `id` と `ok`、`data` または `error` を含みます。更新通知 `{"changed":true}` を受けたら表示中のデータを再取得します。コマンド一覧は [OpenAPI](openapi.yaml) を参照してください。

`mise run --skip-tools wasm` でブラウザの数の計算用に `qk_math.wasm` を生成します。対局エンジンはサーバーに組み込みます。公式ルールやbotを変更したら `mise run --skip-tools rules` で `rules/events.json`、`rules/bots.json`、`rules/bots/patterns.json` を再生成してサーバーを再ビルドします。

## OSS ライセンス

トップページ下部の「[OSS ライセンス](http://localhost:8080/#/licenses)」から、名前やライセンスで絞り込み、各項目を開いて著作権表示と許諾文を読めます。配布版ではオフライン用の保存対象にも含まれます。

初回または依存関係の更新後は `mise run --skip-tools setup` で依存を準備します。`npm --prefix frontend run build` はビルドごとに `frontend/dist/licenses.json` を生成します。開発用の Vite では初回のアクセス時に生成し、再起動まで保持します。

- [Vite プラグイン](../frontend/scripts/licenses.ts) が配信する JavaScript の依存を集め、フォント、ビルド時に挿入される補助コード、ルールと bot のコンパイラの表記を加えます。QR コードのライブラリを更新したら、[同梱する表記](../frontend/src/play/qrcode-notice.txt)も確認してください。
- [Rust 用スクリプト](../frontend/scripts/rust-licenses.mjs) は数の計算用 Wasm とビルド環境向けの対局サーバーについて、Cargo の通常依存と Rust 標準ライブラリを掲載します。共通の依存は一度だけ掲載します。`mise run --skip-tools wasm` で Wasm と一緒に標準ライブラリの著作権表示を `frontend/public/rust-copyright.html` にコピーします。
- Docker の backend イメージには Rust と AssemblyScript の表記を `/usr/share/doc/qk-server/` にも保存します。ベースイメージの OS パッケージは集計対象外です。
- AssemblyScript の更新時は `mise run --skip-tools rules` を実行し、公式ルール・bot と一緒に [LICENSE と NOTICE](../rules/assemblyscript/) をコミットします。`npm --prefix rules test` でインストール済みの原文との一致を確認できます。

## フロントエンドの画面とリンク

開発サーバー、通常のビルド、Docker のいずれでも、統計・学習・大会・クラブを利用できます。ログインやクラブへの参加が必要な操作には、各機能のアクセス権が適用されます。

[svelte.config.js](../frontend/svelte.config.js) で全コンポーネントを Svelte 5 の runes モードに統一しています。入力は `$props`、端末内の状態は `$state`、そこから計算できる値は `$derived` で定義します。イベントは `onclick` などの属性で受け取り、親から渡す表示内容にはスニペットを使います。`$state` のオブジェクトを Web Worker に送るときや `structuredClone` を使う処理に渡すときは、`$state.snapshot` で通常のオブジェクトに変換します。

画面のルーティングは [App.svelte](../frontend/src/App.svelte)、メニューや検索、ホームのショートカットの移動先は [destinations.ts](../frontend/src/destinations.ts) で管理します。インストールしたアプリのショートカットは [Web アプリマニフェスト](../frontend/public/manifest.webmanifest) に定義します。

## テスト

### 変更箇所の確認

ブラウザテストは名前または行番号（例 `tests/navigation.spec.ts:3`）で選べます。`settings.spec.ts` は `room-settings.spec.ts` にも一致するため、1ファイルに絞るときは `tests/settings.spec.ts` と指定します。関連するケースを一度に指定すると、ブラウザと一時サーバーの起動をまとめられます。テストだけを直した場合はビルドを再利用できます。

```sh
# サーバーを起動せず名前と行番号を調べる
npm --prefix frontend run test:e2e -- navigation.spec.ts --list

# ビルド済みの画面を一時サーバーで開き、ヘッダーとフッターを確認する
npm --prefix frontend run test:browser -- navigation.spec.ts -g 'header links|guide link'

# 設定の2画面で幅、文字サイズ、配色を変えて検査する
QK_LAYOUT_PATHS=/settings,/settings/display npm --prefix frontend run test:browser -- layout.spec.ts -g accessibility
```

`QK_LAYOUT_PATHS` は [layout.spec.ts](../frontend/tests/layout.spec.ts) の巡回先をカンマ区切りで指定します。ホームは `/` です。未登録の経路を指定すると失敗します。指定を省いた場合と `verify` では、登録済みの全経路を巡回します。

一時サーバーでの試し対局も `node --test --test-name-pattern='^doubt' frontend/scripts/event-presets.mjs` のように名前で選べます。全件は `node frontend/scripts/event-presets.mjs` です。各ケースは別のゲストで開始し、ビルド回数の上限に合わせてケースの合間に一時サーバーを切り替えます。

### まとめて検証する場合

- `mise run --skip-tools check` はルールの再現性、一時サーバーでの試し対局、Rust のテスト、Svelte の型、フロントのビルドを確認します。
- `mise run --skip-tools verify` は `check` に加え、書式、Clippy、JSON ファイルを使った API 契約、Chromium を使ったブラウザ操作を確認します。API 契約とブラウザの各テストが専用のサーバーを起動します。ブラウザテストは `check` で生成した `frontend/dist` を使って全件実行します。
- `QK_CONTRACT_POSTGRES=1 mise run --skip-tools contract` は専用の PostgreSQL 16 を Docker で起動し、[初期化・ロールバックと API 契約](../scripts/contract/README.md) を確認します。
- 1年分の記録で集計を検査する場合は、テスト専用の PostgreSQL 16 のソケットディレクトリを `QK_TEST_POSTGRES_SOCKET` に設定し、`cargo test --locked -p qk-server storage::tests::postgres_year_of_activity -- --ignored --exact --nocapture` を実行します。専用スキーマに50人が1日4局ずつ対戦した想定で36,500局、365,000手の集計用データを生成し、ページ間の重複や応答サイズ、50セッションでの図鑑と成績の同時取得を確認します。リプレイの本体やブラウザとの通信は含みません。所要時間は環境で変わるため合否の判定には使いません。
- `npm --prefix frontend run test:browser` はビルド済みの画面を使い、同じファイルのケースも並列で実行します。既定のワーカー数は利用可能な CPU 数に応じて最大4です。`npm --prefix frontend run test:browser -- tests/play.spec.ts --workers=1` のように並列数を指定できます。Service Worker は本番ビルドで生成します。
- [共通のテスト設定](../frontend/tests/fixtures.ts) でワーカーごとに一時サーバー、保存先、コンパイラを分けます。同じワーカーのケース間ではサーバーを再利用します。登録やログインの回数制限を共有できない `platform.spec.ts` はケースごとに専用サーバーを使います。
- `mise run --skip-tools e2e` は起動中の開発用インスタンスにデータを書き込むため、既定では直列実行です。初期の接続先は `http://127.0.0.1:5173` です。

### GitHub Actions

[CI](../.github/workflows/ci.yml) はプルリクエストと `main` への push で実行します。Actions 画面から手動でも実行できます。

**Verify** は、ローカルの `verify` と PostgreSQL 版の契約テストを次の6ジョブに分けて並列実行した結果をまとめます。いずれかが失敗してもほかの検証は続き、全件成功したときだけ **Verify** が通ります。

| ジョブ | 検証内容 |
| --- | --- |
| Rust | ワークスペースのテスト、書式、Clippy |
| Rules and frontend | 公式ルールの再現性、試し対局、Svelte と TypeScript の型チェック |
| API (JSON) | ファイル保存での API 契約 |
| API (PostgreSQL) | PostgreSQL 16 の初期化・移行と API 契約 |
| Browser (1/2)、Browser (2/2) | 各ジョブで Wasm とフロントをビルドし、Playwright が全テストを2組に分けて Chromium で実行 |

ブラウザの片方だけを再現するには、ビルド後に `mise run --skip-tools browser --shard=1/2` または `--shard=2/2` を指定します。`test.only` が残っていると CI は失敗します。失敗時のスクリーンショットなどは `playwright-results-1`、`playwright-results-2` に7日間保存されます。

**Docker Compose** も並行して linux/amd64 と linux/arm64 のそれぞれで配布用イメージをビルドし、全サービスの起動後に nginx 経由で API、Service Worker、Wasm、アイコンを取得します。失敗時はサービスのログを表示し、終了時に CI 専用のコンテナとボリュームを削除します。

`main` への push では、上記の検証と並行して **Build GHCR images** が linux/amd64 と linux/arm64 向けのイメージをビルドします。各ビルドが終わると、`ghcr.io/ramdos0207/qkpp-frontend`、`ghcr.io/ramdos0207/qkpp-backend`、`ghcr.io/ramdos0207/qkpp-compiler` に `<SHA>-amd64` または `<SHA>-arm64` のタグで push します。

**Publish multi-platform images to GHCR** はすべての検証とビルドが成功した後に、両アーキテクチャをまとめたタグをコミット SHA（全文）、`latest` の順に公開します。プルリクエストと手動実行では GHCR に push しません。

### 実時間での追加検証

次のスクリプトは通常のテストに含めていません。専用のローカル環境で実行してください。対局履歴は試験後も残ります。

```sh
# 専用のデバッグサーバーとブラウザだけを午前0時直前に合わせて日付変更を確認
npm --prefix frontend run build
npm --prefix frontend run test:browser -- --midnight-fast
# 本番ビルドと一時サーバーで日本時間の午前0時まで待つ。15秒以上前に開始
npm --prefix frontend run test:browser -- --midnight
# 以下はテスト専用の起動中インスタンスを使う
export QK_URL=http://127.0.0.1:8081
# 1時間単位で不在、再接続、時間切れ、通知を確認
node frontend/scripts/correspondence.mjs 2
# フィッシャーで10秒ずつ4手進め、常時接続と再接続・観戦者の局面と時計とチャット・終局を確認
# 例として 16 600 を指定すると実時間160分の試験
node frontend/scripts/long-table.mjs 4 10
# 3人がそれぞれ10局。5段階のbotと対戦し、各局で再接続
node frontend/scripts/endurance.mjs 10 3
# 途中の2回の入力待ちで専用環境を再起動してから Enter
node frontend/scripts/recovery.mjs
# PWAの新版を用意し、入力待ちの間に同じホストとポートでフロントを更新
# 旧画面から復帰後、すべてのタブを閉じてからのキャッシュ切り替えを確認
node frontend/scripts/upgrade.mjs
```
