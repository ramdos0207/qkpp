# 対局サーバー（qk-server）

- HTTP・WebSocket の入口は `src/transport.rs`、セッションは `src/auth.rs`、操作の振り分けは `src/main.rs` です。対局は [対局メモ](../docs/play-notes.md)、大会は [大会メモ](../docs/events-notes.md) も確認してください。
- 応答は要求者の権限と公開範囲に合わせて組み立てます。対局では `Table::view` を使い（終局後の公式卓の数譜は `Room::record` から `Game::view`）、対局者・観戦者それぞれに伏せるべき手札や山札が届かないことをテストしてください。bot の思考には卓の写しを渡しますが、候補選びには自席の表示だけを使ってください。
- 永続化する更新は書き込みロック内で状態のコピーに適用し、保存成功後に確定します。保存項目の追加時は `src/storage.rs`、`src/storage/schema.sql` と各機能の `postgres.rs` を確認し、既存データの読み込みと更新後の再読み込みを検証してください。
- API を変えたら [OpenAPI 定義](../docs/openapi.yaml)、フロントの呼び出し元、[契約テスト](../scripts/contract/AGENTS.md) を合わせて更新してください。

単体テストは `cargo test --locked -p qk-server play::clock::` のように対象を絞り、サーバー全体なら末尾のフィルターを外します。API を変更した場合は `mise run --skip-tools contract` で検証します。Docker がある環境では `QK_CONTRACT_POSTGRES=1 mise run --skip-tools contract` で PostgreSQL の初期化・保存・再起動と API を検証できます。
