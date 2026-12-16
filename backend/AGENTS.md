# 対局サーバー（qk-server）

- HTTP・WebSocket の入口は `src/transport.rs`、セッションは `src/auth.rs`、操作の振り分けは `src/main.rs` です。対局は [対局メモ](../docs/play-notes.md)、大会は [大会メモ](../docs/events-notes.md) も確認してください。
- 応答は要求者の権限と公開範囲に合わせて組み立てます。対局では `Game::view` を使い、対局者・観戦者それぞれに伏せるべき手札や山札が届かないことをテストしてください。
- 永続化する更新は書き込みロック内で状態のコピーに適用し、保存成功後に確定します。保存項目の追加時は `src/storage.rs` と `src/storage/changes.rs` を確認し、既存データの読み込みと更新後の再読み込みを検証してください。
- API を変えたら [OpenAPI 定義](../docs/openapi.yaml)、フロントの呼び出し元、[契約テスト](../scripts/contract/AGENTS.md) を合わせて更新してください。

単体テストは `cargo test --locked -p qk-server`、API の検証は `mise run --skip-tools contract` で実行します。
