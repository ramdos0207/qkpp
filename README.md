# QK++

素数大富豪のWebアプリです。友達やbotとの対局、素数判定、対面の審判・記録を一つのサイトで使えます。

## 起動する

Docker と Docker Compose が使える環境で、このリポジトリのルートから実行します。

```sh
docker compose up -d --build --wait
docker compose ps
```

[ホーム](http://localhost:8080/) を開きます。初回はイメージの取得とビルドに時間がかかります。ホーム、アイコン、アプリのマニフェストとAPIへの疎通を起動時に確認します。起動できない場合は `docker compose logs backend` で起動状況を確認してください。ポートが使用中なら `QK_PORT=8081 docker compose up -d --build` で変更できます。

「統計」「学習」「大会」「クラブ」は、Docker と開発サーバーのどちらでも初期状態では無効です。必要な機能を[フロントエンドのビルド時に選べます](docs/dev.md#フロントエンドの機能フラグ)。

ヘッダーの「プレイ」「素数判定」にマウスを合わせると、各トップページのカードやタブと同じ一覧が開きます。項目自体をクリックすると、その項目のトップページに移動します。キーボードでは Tab で項目に移り、↓ で一覧に入り、Esc で閉じます。タッチ端末では右上のメニューから選べます。

[ログイン画面](http://localhost:8080/#/user/login)で「メールアドレスでログイン」または「メールアドレスで新規登録」を選ぶと、入力フォームが開きます。[traQ認証](#traqでログインする任意)を設定すると、先頭に「traQでログイン」が表示されます。ゲストの表示名は待合室で変更できます。

メールアドレスまたはtraQでログインすると、ホームが開きます。右上のアイコンから[ユーザー](http://localhost:8080/#/user)ページを開けます。「クラブ」を有効にしている場合は「アカウント」の次に[クラブ](http://localhost:8080/#/clubs)タブが表示されます。フッターからは「使い方」と「フィードバック」を開けます。オンライン人数は[対局ロビー](http://localhost:8080/#/play)で確認できます。

フッターや「機能を探す」で「フィードバック」を選ぶと、今のページの上に送信フォームが開きます。閉じるボタン、Esc キー、フォームの外側のクリックで元の操作に戻れます。ゲストでも意見や不具合を2000文字まで送れます。ログイン中はユーザーIDも管理者に伝わります。投稿を読めるのは[管理者](docs/dev.md)だけです。管理者は右上のプロフィールから「ユーザー」の[フィードバック一覧](http://localhost:8080/#/feedback/admin)タブを開けます。

管理者は「ユーザー」の[初期データ](http://localhost:8080/#/user/admin)タブで「初期データをシード」を押すと、5人の公式botによる公開レート戦55局を記録できます。対象のユーザーIDがすでに使われている場合は、その登録者の成績にも反映されます。[対象者と保存内容](docs/dev.md#初期データのシード)を確認してから実行してください。

[アプリ内の使い方](http://localhost:8080/#/guide)から、実際の札で手順を試せます。「使い方」の[bot SDK](http://localhost:8080/#/guide/bot-sdk)タブでは、botの関数や定数を検索できます。PCでは Ctrl / ⌘ + K で機能を探せます。スマホではメニューの「機能を探す」を使います。機能名のほか `6X7` や `6=2*3` で判定や検算に進めます。

- **友達と遊ぶ**　「部屋を作る」で待合室を開き、招待リンクを共有します。空席のある公開部屋にはホームから直接入れます。初期設定では同じPCからだけアクセスできます。
- **botと対局する**　[対局ロビー](http://localhost:8080/#/play)では公式botを選ぶとすぐに対局できます。ログイン中にホームやロビーから公式botと対局するとレート戦になります。ホームや待合室では、選んだプリセットに対応する[公開bot](docs/bot.md)とも対局できます。保存した設定は[部屋テンプレート](http://localhost:8080/#/play/templates)から使えます。
- **練習する（学習を有効にした場合）**　[今日の学習](http://localhost:8080/#/learn)から「はじめる」「解く」「作る」「一人で遊ぶ」を選びます。初めてなら「はじめる」で札の出し方から練習できます。
- **ルールを組む**　[ルールとプリセット](http://localhost:8080/#/rules)で、[素数大富豪](http://localhost:8080/#/rules/compose/standard)・[普通の大富豪](http://localhost:8080/#/rules/compose/classic)・[ダウト](http://localhost:8080/#/rules/compose/doubt)などを選び、TOML と AssemblyScript を編集します。「試し対局を始める」でサーバー上の一時卓で動作を確認し、「オンラインで遊ぶ」で部屋を作れます。
- **対局を振り返る**　[履歴](http://localhost:8080/#/history)では札・数・式・戦術で過去の手を検索できます。「直前から考える」で相手の札を伏せて選び直し、終局時の数譜と比べられます。
- **数を調べる**　[素数判定](http://localhost:8080/#/math)に `1213` や `QK` を入力すると、その場で判定されます。同じ欄に `6=2×3` のような式を入力すると、合成数出しを検算できます。履歴に残すには「詳細を表示」をオンにして、判定・検算ボタンか Enter で確定します。対面で使う際は事前に[対局支援](http://localhost:8080/#/math/live)でオフライン判定用ファイルの保存状況を確認し、オフラインでの再起動を試してください。
- **図鑑を育てる（統計を有効にした場合）**　[ユーザー](http://localhost:8080/#/user)から登録します。ゲストのまま遊んでも、同じブラウザでその日のうちに新規登録すると記録を引き継げます。日付の区切りは日本時間の午前0時です。

試し対局、局面の検討、数譜の再現を含め、対局にはサーバーへの接続が必要です。試し対局と検討の卓は接続が切れると終了し、対局履歴や成績には残りません。

素数大富豪系の公式プリセットを既定のルールで遊ぶと、登録者が初めて正しく出した素数が対局結果に表示されます。サイト全体でも初めてなら「新種発見」です。bot戦も対象です。図鑑では「実戦で出した素数」と、調べた数、学習や指し直しで出した数、自己申告を区別します。自作デッキでの記録は自己申告になります。

[ルール作成と局後検討の操作例](docs/guide.md)では、プリセットの編集と公開、同じ配札での比較方法、記録の扱いを紹介します。

## traQでログインする（任意）

[traQ BOT Console](https://bot-console.trap.jp/clients) でシークレットを使う OAuth 2.0 クライアントを作成し、スコープに `openid` を指定します。リダイレクト URI はブラウザで開く URL に合わせて登録します。

| 起動方法 | リダイレクト URI |
| --- | --- |
| Docker Compose | `http://localhost:8080/api/auth/traq/callback` |
| `mise run --skip-tools dev` | `http://127.0.0.1:5173/api/auth/traq/callback` |

ルートの [`.env.example`](.env.example) を参考に、同じ場所の `.env` に `QK_TRAQ_CLIENT_ID`、`QK_TRAQ_CLIENT_SECRET`、`QK_TRAQ_REDIRECT_URI` を設定します。変更後は `docker compose up -d --build` を実行するか、開発サーバーを再起動してください。未設定なら「traQでログイン」は非表示です。

[ログイン画面](http://localhost:8080/#/user/login)で「traQでログイン」を選ぶと、初回は新しいアカウントを作り、traQの公開アイコンを取り込みます。その日のゲスト記録と環境設定も引き継ぎます。メールで登録したアカウントとは別になります。[公開時の設定と保存項目](docs/dev.md#traq-認証)も確認してください。

## 保存と停止

Compose はフロント、対局サーバー、AssemblyScript コンパイラ、PostgreSQL 16 を起動します。停止するには `docker compose down` を使います。データは名前付きボリュームに残ります。**`down -v` はデータも削除します。** 更新前にはリポジトリ外の安全な場所へバックアップしてください。

```sh
umask 077
docker compose exec -T db pg_dump -U qkpp -Fc qkpp > "$HOME/qkpp-$(date +%Y%m%d-%H%M%S).dump"
```

旧版の PostgreSQL は初回起動時に自動移行します。更新前に[移行手順と復元方法](docs/dev.md#postgresql-での保存と移行)を確認してください。旧版に戻す場合は更新前のバックアップが必要です。

アプリの更新は対局や対面記録が終わってから行います。記録を残すには同じComposeプロジェクトを使い、ブラウザでも同じホスト名を使ってください。`localhost` と `127.0.0.1` ではログイン状態と端末内の保存領域が分かれます。画面に旧版が残った場合は、QK++のタブを1枚にして「更新して開き直す」を押すか、すべて閉じてから開き直してください。

公開する場合は [運用・開発ガイド](docs/dev.md) の接続設定、管理権限、保存範囲と制限を確認してください。初期構成はローカル向けです。

## 開発する

Linux で [mise](https://mise.jdx.dev/) とシステムのビルド用ヘッダーを用意します。`mise.toml` の内容を確認して実行してください。

```sh
mise trust
mise install node rust clang
mise run --skip-tools setup
mise run --skip-tools dev
```

[開発画面](http://127.0.0.1:5173/) を開きます。開発用の保存先は `data/qk.json` です。環境に `DATABASE_URL` があるとそのDBを使うため、開発用の接続先かを確認してください。

```sh
# ブラウザテストの初回のみ
(cd frontend && npx playwright install chromium)
mise run --skip-tools verify
```

インストール済みの Chrome を使う場合は、代わりに `CHROME_PATH=/usr/bin/google-chrome mise run --skip-tools verify` を実行できます。検証用のサーバーと記録は一時的に作られます。

[GitHub Actions の CI](docs/dev.md#github-actions) では、プルリクエストと `main` への push で `verify` に加えて PostgreSQL 16 の移行と API 契約、Docker Compose の起動を確認します。

## 関連資料

- [機能と資料の一覧](docs/specification.md)・[操作例](docs/guide.md)・[自作ルールの書き方](rules/README.md)
- [構成・運用・テスト](docs/dev.md)・[HTTP / WebSocket API](docs/openapi.yaml)
