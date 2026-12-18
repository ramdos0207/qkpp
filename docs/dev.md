# 運用・開発ガイド

起動と停止は [README](../README.md) を参照してください。

## 構成と保存先

| 部分 | 入口 | 担当 |
| --- | --- | --- |
| UI | `frontend/src/App.svelte` | Svelte 5、TypeScript、ハッシュルーティング。共通の通信・環境設定は `app.ts` と `preferences.ts` |
| HTTP と WebSocket | `backend/src/transport.rs` | Axum。セッションは `auth.rs`、機能ごとの振り分けは `main.rs` |
| 対局 | `backend/src/play/` | 待合室、時計、bot、手番、公開範囲に応じた情報の切り分け、リプレイ |
| ルール | `engine/src/`、`rules/` | Rust の対局状態と探索、AssemblyScript の公式ルール、Wasm の実行と検証 |
| 数の計算 | `math/src/` | Rust。サーバーとブラウザの Web Worker で共用。大きな数は文字列で通信 |
| 学習・対面 | `backend/src/learning.rs`、`frontend/src/numbers/` | デイリー、詰め、対面記録、インポート |
| 大会・コミュニティ | `backend/src/events.rs`、`social.rs` | 組み合わせ、進行、クラブ、フォロー、通知、通報 |
| 図鑑・成績 | `backend/src/stats/` | 出会い、実績、レート、統計と公開範囲 |
| 保存 | `backend/src/storage.rs` | Compose は PostgreSQL 16。単体起動で `DATABASE_URL` がない場合はローカルファイル |

サーバーは起動時に保存済みの状態をメモリーへ読み込みます。更新は書き込みロック内で状態のコピーに適用し、保存が成功してから確定します。PostgreSQL では更新した区画を一度の `MERGE` で反映します。開発用ファイルは全体を一時ファイルへ書き出して置換します。

同じDBにつき対局サーバーを1プロセスだけ動かします。PostgreSQL のアドバイザリーロックを失ったプロセスは終了し、Compose の再起動後に最後の確定状態から再開します。**停止中も手番の期限は経過します。** レート戦や大会の開催中は更新を避けてください。対局数に応じて履歴の保存容量とメモリー使用量が増えるため、定期的に確認してください。

## Compose を使う場合

`compose.yaml` は Nginx のみをホストへ公開します。DB は TCP 接続を無効にしており、バックエンドとの共有ボリューム上の Unix ソケット経由で認証なしのローカル接続を許可しています。ほかのコンテナからソケットやデータボリュームを参照できないようにしてください。

| 環境変数 | 既定値 | 使い方 |
| --- | --- | --- |
| `QK_LISTEN` | `127.0.0.1` | フロントを公開するホスト側のIPアドレス |
| `QK_PORT` | `8080` | フロントのホスト側ポート |
| `QK_ADMIN_ID` | 空 | 通報の処理や殿堂入りを扱う登録者の内部ID。ログイン後「ユーザー」の「アカウントの内部ID」からコピー |
| `QK_SECURE_COOKIE` | `0` | HTTPS で運用する場合は `1`。HTTP での検証時は `0` |

設定はローカルの `.env` などで管理し、変更後は同じ Compose プロジェクトで `docker compose up -d` を実行します。リポジトリには設定、DBやバックアップを含めないでください。セッションは HttpOnly の Cookie で保持され、同じホスト名ならポートが違っても共有されます。テストと実運用はホスト名やブラウザプロファイルを分けてください。

### 外部からアクセスする場合

- TLS を終端するリバースプロキシを用意し、サイトのルートに配信します。ブラウザに見える Host を維持し、`/api/ws` の Upgrade と長時間接続を許可してください。対面ツールのオフライン起動や通知には localhost または HTTPS が必要です。
- Nginx はバックエンドへ `X-Real-IP` を上書きして渡します。前段がプロキシのときは、そのアドレスが全員に使われると認証の回数制限を共有します。アクセス元ごとに制御する場合は信頼するプロキシを限定して実際の接続元を復元してください。
- メールアドレスの到達確認やパスワード再発行メールはありません。公開前にアカウントの扱い、通報の確認、データ保持期間や問い合わせ窓口を決めてください。ブラウザ通知はサイトを開いている間に利用でき、閉じていた期間の通知は次の接続時にサイト内で確認できます。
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

`mise run --skip-tools dev` で API と Vite を並行して起動します。別々のターミナルで `mise run --skip-tools api` と `mise run --skip-tools ui` を実行することもできます。

| 環境変数 | 既定値 | 対象 |
| --- | --- | --- |
| `QK_BIND` | `127.0.0.1:34157` | API の待ち受け先 |
| `QK_BACKEND` | `http://127.0.0.1:34157` | Vite の API 転送先 |
| `DATABASE_URL` | 未設定 | PostgreSQL の接続文字列。サーバーはローカルの非TLS接続を想定 |
| `QK_DATA` | `data/qk.json` | DB が未指定の場合の開発用ファイル |
| `QK_ORIGIN` | リクエストの Host に一致する HTTP / HTTPS | ブラウザの Origin を固定する場合の値。末尾のスラッシュなし |
| `QK_BEHIND_PROXY` | 未設定 | 信頼するプロキシからのみ接続を受ける場合、`1` で `X-Real-IP` を使用 |

`POST /api/session` でセッションを取得してから `/api/ws` に接続します。要求は `{"id":1,"op":"play.lobby","data":{}}` の形式で、応答は同じ `id` と `ok`、`data` または `error` を含みます。更新通知 `{"changed":true}` を受けたら表示中のデータを再取得します。コマンド一覧は [OpenAPI](openapi.yaml) を参照してください。

`mise run --skip-tools wasm` でブラウザの数の計算用に `qk_math.wasm` を生成します。対局エンジンはサーバーに組み込みます。公式ルールを変更したら `mise run --skip-tools rules` で `rules/events.json` と `rules/bots.json` を再生成してサーバーを再ビルドします。

旧方式の実行環境は廃止しました。旧ルール・公開作品・部屋テンプレートの自動変換はありません。旧データのある環境では切り替え前にバックアップを確保し、複製で起動を確認してください。公式設定に付いていた未使用の拡張欄は保存データの読込時に除外します。旧方式の独自設定や作品が含まれるデータでは起動時に読込エラーになる場合があります。

## テスト

- `mise run --skip-tools check` はルールの再現性、一時サーバーでの試し対局、Rust のテスト、Svelte の型、フロントのビルドを確認します。
- `mise run --skip-tools verify` は上記に加え、書式、Clippy、API 契約、Chromium を使ったブラウザ操作を確認します。API 契約とブラウザの各テストが専用のサーバーを起動します。
- ビルド済みの画面だけ再検査する場合は `npm --prefix frontend run test:browser -- platform.spec.ts` のようにファイル名を指定できます。Service Worker は本番ビルドで生成します。
- `mise run --skip-tools e2e` は起動中の開発用インスタンスにデータを書き込みます。初期の接続先は `http://127.0.0.1:5173` です。

### 実時間での追加検証

次のスクリプトは通常のテストに含めていません。専用のローカル環境で実行してください。対局履歴は試験後も残ります。

```sh
# 専用のデバッグサーバーとブラウザだけを午前0時直前に合わせて日付変更を確認
npm --prefix frontend run test:browser -- --midnight-fast
# 本番ビルドと一時サーバーで日本時間の午前0時まで待つ。15秒以上前に開始
npm --prefix frontend run test:browser -- --midnight
# 以下はテスト専用の起動中インスタンスを使う
export QK_URL=http://127.0.0.1:8081
# 1時間単位で不在、再接続、時間切れ、通知を確認
node frontend/scripts/correspondence.mjs 2
# フィッシャーで10秒ずつ4手進め、常時接続と再接続・2操作遅延・終局を確認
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
