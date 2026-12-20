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

### PostgreSQL での保存と移行

起動時に復元する卓は待合室と未終局の卓だけです。一時停止中や通信対局の卓も含みます。接続状況、bot の処理、一時ビルドはプロセス内で管理します。アカウントやセッション、終局済みの卓、履歴は操作ごとに DB から取得します。

- [テーブル定義](../backend/src/storage/schema.sql) の `qk_rooms` はエンジンの状態を卓ごとに保持します。チャットと招待は別テーブルで管理します。`qk_matches`、`qk_results`、`qk_hands` は対局、順位・レート変動、数を出した手をそれぞれ記録します。対局の確定順は `qk_matches.seq` で管理します。
- 図鑑の出会いは `qk_encounters` に追記します。図鑑・成績・ランキングは SQL で集計します。手順検索は対象のリプレイを最大8卓ずつ読み、要求者が閲覧できるか判定します。全履歴や図鑑を一覧で返す API は、結果件数に応じた通信量と一時メモリーを使います。
- サーバーは書き込み用に1接続、読み取り用に4接続を使います。更新は書き込みロックを取り、セッションの再確認から変更行の保存までを1トランザクションで実行します。終局時は対局結果、レート、大会結果、通知も一緒に確定し、その後で常駐する卓とクライアントへ反映します。

同じ DB につき対局サーバーは1プロセスです。DB 接続を失うとプロセスは終了し、Compose の再起動後に最後の確定状態から再開します。**停止中も手番の期限は経過します。** レート戦や大会の開催中は更新を避けてください。

旧版から更新するときは、先にバックアップを取得して[別プロジェクトで復元を試してください](#バックアップの復元を試す)。初回起動時に `qk_state` または `qk_items` から自動移行します。旧スナップショットは全体を、`qk_items` は32行ずつ読み込みます。移行中は旧データと新しいテーブル、インデックスの両方に必要な空き容量を確保してください。

バージョン1のDBでは、初回起動時に終局済みの卓を8卓ずつ読み、手番と札の移動記録からターン数と最初の3つの場を集計して `qk_rooms.turn_summary` に保存します。過去のルールは再実行しません。対局が多い場合は初回起動に時間がかかります。

バージョン1と2のDBには、traQの識別子を保存する `qk_users.traq_id` を一意制約付きで追加します。既存ユーザーの値は NULL のまま保持します。

バージョン1〜3のDBには、フィードバックの本文と送信日時を保存する `qk_feedback` を追加します。ログイン中の投稿には送信者の内部IDを保存します。ゲストの投稿には登録後もIDをひも付けません。

バージョン1〜4のDBには、`qk_users` にアイコン画像の版を表す `icon_id` とPNGデータの `icon_png` を追加します。既存の文字アイコンはそのまま残ります。ブラウザからは128×128ピクセルの画素だけを受け取り、サーバーでPNGを生成します。画像の取り外しと退会で両列をNULLに戻します。

バージョン1〜5のDBでは、旧テーブル `qk_reports` を `qk_legacy_reports` に改名して既存の記録を残します。アプリはこのテーブルを読み書きせず、新規DBにも作成しません。既存アカウントの利用停止状態は変わりません。

バージョン1〜6のDBには、戦術エクスプローラー用の `qk_hands.field_play` を追加します。初回起動時に数を出した対局を8卓ずつ読み、保存した局面から空の場での結果と返しの有無を復元します。ルールは再実行しません。復元できない局や対象外の手ではNULLのままにします。対局が多い場合は初回起動に時間がかかります。

移行は1トランザクションです。形式の競合や履歴の欠番、読み込みエラーがあれば変更を取り消して起動を中止します。成功すると `qk_schema` にバージョン7が記録されます。**移行後の DB に旧版を接続しないでください。** 旧版に戻す場合は更新前のバックアップを別の空の DB に復元します。

`DATABASE_URL` が未設定の場合は開発用の JSON ファイルを使います。この構成では従来どおり全件をメモリーに読み込み、更新ごとに全体を一時ファイルへ書き出して置換します。ファイルから PostgreSQL への自動移行はありません。開発用ファイルと旧形式の `qk_state`、`qk_items` の読み込みでは、廃止した `social.reports` を無視し、次の保存には含めません。

## Compose を使う場合

`compose.yaml` は Nginx のみをホストへ公開します。DB は TCP 接続を無効にしており、バックエンドとの共有ボリューム上の Unix ソケット経由で認証なしのローカル接続を許可しています。ほかのコンテナからソケットやデータボリュームを参照できないようにしてください。

| 環境変数 | 既定値 | 使い方 |
| --- | --- | --- |
| `QK_LISTEN` | `127.0.0.1` | フロントを公開するホスト側のIPアドレス |
| `QK_PORT` | `8080` | フロントのホスト側ポート |
| `QK_ADMIN_ID` | 空 | フィードバックを閲覧できる登録者の内部ID。プロフィールの「アカウント」→「アカウントの内部ID」からコピー |
| `QK_SECURE_COOKIE` | `0` | HTTPS で運用する場合は `1`。HTTP での検証時は `0` |

設定はローカルの `.env` などで管理し、変更後は同じ Compose プロジェクトで `docker compose up -d` を実行します。リポジトリには設定、DBやバックアップを含めないでください。セッションは HttpOnly の Cookie で保持され、同じホスト名ならポートが違っても共有されます。テストと実運用はホスト名やブラウザプロファイルを分けてください。

### traQ 認証

[初期設定](../README.md#traqでログインする任意)は Compose と開発サーバーで共通です。Compose では次の値をバックエンドだけに渡します。単体起動では対局サーバーが作業ディレクトリの `.env` から次の3項目だけを使い、プロセスの環境変数を優先します。

| 環境変数 | 設定する値 |
| --- | --- |
| `QK_TRAQ_CLIENT_ID` | traQに登録したクライアントID |
| `QK_TRAQ_CLIENT_SECRET` | そのクライアントのシークレット。フロントの環境変数やビルドに含めないでください |
| `QK_TRAQ_REDIRECT_URI` | `https://公開ホスト名/api/auth/traq/callback`。traQへの登録値と一致させてください。HTTPは localhost、127.0.0.1、[::1] のみ許可します |

公開時は HTTPS で配信し、`QK_SECURE_COOKIE=1` を設定します。前段のプロキシでもコールバックのクエリをログに記録しないでください。バックエンドから `https://q.trap.jp` へ HTTPS 接続できる必要があります。

認可コード方式で PKCE（S256）を使います。認証の開始から5分以内に同じブラウザで完了してください。対局サーバーを再起動した場合はやり直してください。[traQのIDトークン](https://github.com/traPtitech/traQ/blob/master/router/oauth2/token_endpoint.go)の署名、発行元、宛先、期限、nonce を確認し、`sub` を非公開の識別子として保存します。認可コードとトークンは永続化しません。

初回登録時は [traQ ID](https://github.com/traPtitech/traQ/blob/master/service/oidc/userinfo.go) を公開の表示名とユーザーIDの初期値にします。ユーザーIDは小文字に変換し、形式が合わないときや使用中のときは自動生成します。表示名はあとから編集できます。

初回登録時のみ、対局サーバーが認証済みの `preferred_username` を使い、`https://q.trap.jp/api/v3/public/icon/{username}` から公開アイコンを取得します。PNG・GIFの最初のフレームの中央を正方形に切り抜き、通常のアイコンと同じ128×128ピクセルのPNGで保存します。取得や変換に失敗した場合は画像なしで登録します。再ログイン時はアイコンを再取得せず、登録済みの名前や設定も上書きしません。

ログアウトの対象は QK++ だけです。退会はアカウント設定で確認欄にチェックし、登録時と同じtraQアカウントで認証すると確定します。

### 自作ルールとbotのビルド

ブラウザは `rules.build` で TOML と配置した AssemblyScript（JSONで160KiB・32ファイルまで）、または単体のbotソース（96KiBまで）を送ります。対局サーバーはセッションと入力を確認し、DBのロックを解放してから専用サービスに渡します。ビルドは全体で同時に1件、1分間に利用者ごとに45件、IPごとに90件までです。混雑時は再試行してください。

Compose の `compiler` はネットワークを無効にし、非特権ユーザーで動きます。対局サーバーとの通信には専用ボリュームの `/run/qk-compiler/compiler.sock` だけを使います。DBや認証情報は渡しません。ルートファイルシステムは読み取り専用で、CPU 1コア分、メモリ512MiB、プロセス数64を上限とします。ビルドごとに空の環境変数で子プロセスを起動し、10秒で強制終了します。コンパイラの引数とSDKは固定し、ソースの読み込みと出力はメモリ上で行います。生成物は Node.js の版、依存関係のロックファイル、コンパイル処理、SDK、入力から計算した SHA-256 をキーに最大64件、10分間キャッシュします。

対局サーバーは Wasm を検証して本人用のビルドIDを返します。一時ビルドはメモリ上に最大30分、1人12件・全体96件まで保持します。期限切れや再起動後はソースから再ビルドできます。リクエスト本文や診断結果には非公開のソースを含むため、ログに記録しないでください。

公開時には `rules.save` でビルドIDを指定し、対応するソース・生成物・ハッシュを同じ版に保存します。`rules.get` で取得した公開版のビルドIDはその版の公開中だけ利用できます。卓とテンプレートには生成物とハッシュが残り、公開の取り消しやコンパイラの停止後も使えます。botの公開には `botTarget` で公式プリセットのキーか公開プリセットの版IDを、`botLevel` でSDKに渡す固定値を指定します。卓では `policy.official` で公式botのID、`policy.buildId` で公開botの版IDか本人用ビルドIDを選びます。実行時のメモリや処理量の制限はすべての卓で有効です。

移行前にソースだけを公開した作品は、編集画面で開いてビルドできます。既存の対局とリプレイは当時の状態を維持します。旧テンプレートや再戦でサーバーのビルド記録がない自作ルール・botを使う場合は、ソースからビルドして卓やテンプレートを作り直してください。ブラウザから直接 Wasm を送る旧クライアントはページを更新してください。

### 外部からアクセスする場合

- TLS を終端するリバースプロキシを用意し、サイトのルートに配信します。ブラウザに見える Host を維持し、`/api/ws` の Upgrade と長時間接続を許可してください。対面ツールのオフライン起動や通知には localhost または HTTPS が必要です。
- Nginx はバックエンドへ `X-Real-IP` を上書きして渡します。前段がプロキシのときは、そのアドレスが全員に使われると認証の回数制限を共有します。アクセス元ごとに制御する場合は信頼するプロキシを限定して実際の接続元を復元してください。
- メールアドレスの到達確認やパスワード再発行メールはありません。公開前にアカウントの扱い、データ保持期間や問い合わせ窓口を決めてください。ブラウザ通知はサイトを開いている間に利用でき、閉じていた期間の通知は次の接続時にサイト内で確認できます。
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

旧方式の実行環境は廃止しました。旧ルール・公開作品・部屋テンプレートの自動変換はありません。旧データのある環境では切り替え前にバックアップを確保し、複製で起動を確認してください。公式設定に付いていた未使用の拡張欄は保存データの読込時に除外します。旧方式の独自設定や作品が含まれるデータでは起動時に読込エラーになる場合があります。

## フロントエンドの機能フラグ

`VITE_FEATURES` に、表示する機能の名前をカンマ区切りで指定します。`mise run dev`、`npm --prefix frontend run build`、Docker の初期設定では4機能とも無効です。未指定・空文字・一覧にない名前では有効になりません。

| 名前 | 表示する機能 |
| --- | --- |
| `stats` | 統計、素数図鑑、プロフィールの成績 |
| `learn` | 学習（遊び方、詰め問題、局面エディタ、一人で遊ぶ、タイムアタック、デイリーチャレンジ） |
| `events` | プレイの大会、対局支援からの大会結果の登録 |
| `clubs` | ユーザーのクラブ、クラブ限定の部屋 |

クラブ限定の大会と団体戦には `events` と `clubs` の両方が必要です。通常の対局支援や対局履歴、局後検討は4機能が無効でも使えます。

```sh
# 学習だけを使って開発する
VITE_FEATURES=learn mise run --skip-tools dev

# 統計と学習を有効にした配布用ファイルを作る
VITE_FEATURES=stats,learn npm --prefix frontend run build

# Docker Compose で大会とクラブを有効にする
VITE_FEATURES=events,clubs docker compose up -d --build --wait
```

Docker Compose で設定を保存するには、リポジトリのルートにある `.env` に `VITE_FEATURES=stats` などと記入し、`docker compose up -d --build` を実行します。

変更後は開発サーバーを再起動するか、フロントエンドを再ビルドします。起動済みのコンテナの環境変数やブラウザ設定では切り替えられません。無効な機能はメニュー、検索、ホームのショートカット、通知、他の画面からのリンクに表示されず、URL を直接開くと「ページが見つかりません」と表示されます。フロントエンドの表示だけを制御するため、サーバーの API や記録の保存、アクセス権は変わりません。

機能を追加するときは [`features.ts`](../frontend/src/features.ts) にルート名を登録します。メニューと検索には [`destinations.ts`](../frontend/src/destinations.ts) を使います。画面に直接置くリンクやボタンは `{#if features.learn}` などで囲み、データから取得するリンクは `pageEnabled(path)` で判定します。

## テスト

- `mise run --skip-tools check` はルールの再現性、一時サーバーでの試し対局、Rust のテスト、Svelte の型、フロントのビルドを確認します。
- `mise run --skip-tools verify` は `check` に加え、書式、Clippy、JSON ファイルを使った API 契約、Chromium を使ったブラウザ操作を確認します。API 契約とブラウザの各テストが専用のサーバーを起動します。通常ビルドで機能フラグを検査した後、全機能を有効にしたテスト用ビルドを `frontend/.vite/test` に作成し、ブラウザテストを一通り実行します。
- `QK_CONTRACT_POSTGRES=1 mise run --skip-tools contract` は専用の PostgreSQL 16 を Docker で起動し、[移行・ロールバックと API 契約](../scripts/contract/README.md) を確認します。
- ビルド済みの画面だけ再検査する場合は `npm --prefix frontend run test:browser -- platform.spec.ts` のようにファイル名を指定できます。Service Worker は本番ビルドで生成します。`test:browser` では、登録やログインの回数制限がほかのテストに影響しないよう、`platform.spec.ts` の各テストで個別の一時サーバーを起動します。
- `mise run --skip-tools e2e` は起動中の開発用インスタンスにデータを書き込みます。初期の接続先は `http://127.0.0.1:5173` です。

ブラウザテストを個別に実行するときは、ビルドまたは開発サーバーと同じ `VITE_FEATURES` をテストにも設定します。無効な機能が必要なテストはスキップします。

```sh
VITE_FEATURES=stats,learn npm --prefix frontend run build
VITE_FEATURES=stats,learn npm --prefix frontend run test:browser -- features.spec.ts navigation.spec.ts
```

### GitHub Actions

[CI](../.github/workflows/ci.yml) はプルリクエストと `main` への push で次の2ジョブを並行して実行します。Actions 画面から手動でも実行できます。

- **Verify** は `mise.toml` のツールを使い、`setup`、Chromium のインストール、`verify`、PostgreSQL 版の `contract` を実行します。Playwright の `test.only` が残っていると CI は失敗します。ブラウザテストの失敗箇所は GitHub 上で確認でき、スクリーンショットなどは実行結果の `playwright-results` に7日間保存されます。
- **Docker Compose** は配布用イメージをビルドし、全サービスの起動後に nginx 経由で API、Service Worker、Wasm、アイコンを取得します。失敗時はサービスのログを表示し、終了時に CI 専用のコンテナとボリュームを削除します。

### 実時間での追加検証

次のスクリプトは通常のテストに含めていません。専用のローカル環境で実行してください。対局履歴は試験後も残ります。

```sh
# 専用のデバッグサーバーとブラウザだけを午前0時直前に合わせて日付変更を確認
VITE_FEATURES=learn npm --prefix frontend run build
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
