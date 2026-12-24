# QK++

QK++ は、トランプの札を並べて素数を作る「素数大富豪」の Web アプリです。友達や bot と対局でき、対面での素数判定や記録にも使えます。

## Docker Compose で起動する

リポジトリのルートで次のコマンドを実行し、[http://localhost:8080](http://localhost:8080/) を開きます。

```sh
docker compose up -d --build --wait
```

- **bot と遊ぶ**　[対局ロビー](http://localhost:8080/#/play)で公式 bot を選びます。ログイン中はレート戦になります。
- **友達と遊ぶ**　「部屋を作る」で待合室を開き、招待リンクを共有します。別の端末から遊ぶには[外部接続の設定](docs/dev.md#外部からアクセスする場合)が必要です。
- **数を調べる**　[素数判定](http://localhost:8080/#/math)に `QK`（1213）や `6=2×3` を入力して、素数判定や式の検算を試せます。

札の出し方は[遊び方](http://localhost:8080/#/learn/tutorial)で試せます。[統計](http://localhost:8080/#/stats)、[学習](http://localhost:8080/#/learn)、[大会](http://localhost:8080/#/events)、[クラブ](http://localhost:8080/#/clubs)も追加設定なしで利用できます。

## 停止と更新

`docker compose down` で停止してもデータは残ります。**`docker compose down -v` はデータも削除します。**

リリース版の保存形式は v1 です。開発中のデータは引き継ぎません。切り替え前に対局を終えてバックアップを取り、[空の DB または新しい開発用ファイル](docs/dev.md#postgresql-での保存と初期化)を指定してください。

```sh
umask 077
docker compose exec -T db pg_dump -U qkpp -Fc qkpp > "$HOME/qkpp-$(date +%Y%m%d-%H%M%S).dump"
```

## traQでログインする（任意）

1. [traQ BOT Console](https://bot-console.trap.jp/clients) でシークレットを使う OAuth 2.0 クライアントを作成し、スコープに `openid` を指定します。
2. [.env.example](.env.example) にある起動方法別のリダイレクト URI を traQ に登録し、ルートの `.env` に[同じ URI と認証情報](docs/dev.md#traq-認証)を設定します。
3. `docker compose up -d` を実行するか、開発サーバーを再起動します。

## 開発する

Linux に [mise](https://mise.jdx.dev/) とビルド用ヘッダーを用意します。起動前に `DATABASE_URL` が開発用 DB を指していることを確認してください。未設定なら `data/qk.json` に保存します。

```sh
mise trust
mise install node rust clang
mise run --skip-tools setup
mise run --skip-tools dev
```

開発画面は [http://127.0.0.1:5173](http://127.0.0.1:5173/) です。[テスト](docs/dev.md#テスト)は `mise run --skip-tools verify` で実行します。初回は先に `(cd frontend && npx playwright install chromium)` を実行してください。

## 関連資料

- [機能と標準ルール](docs/specification.md)・[操作ガイド](docs/guide.md)・[自作ルール](rules/README.md)・[bot 開発](docs/bot.md)
- [運用・開発ガイド](docs/dev.md)・[HTTP / WebSocket API](docs/openapi.yaml)
