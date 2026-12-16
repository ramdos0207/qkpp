# 対局エンジン（qk-engine）

変更前に [ルールと bot の仕様](../docs/engine-notes.md) の該当箇所を確認してください。

- 対局の状態遷移は `src/game.rs`、Wasm ルールの実行は `src/rules.rs`、bot の候補生成は `src/advice.rs`、詰め探索は `src/solve.rs` が入口です。公式ルールの関数は [rules](../rules/AGENTS.md) で管理します。
- 保存用の `Game` と各席・観戦者向けの `Game::view` を区別してください。bot の判断に、その席から見えない札の情報を使わないでください。
- 手番や判定を変えたら、同じ配札と操作列で局面を再現できること、過去の数譜やリプレイが当時の挙動を保つことを `engine/tests/` で確認してください。

Rust 側は `cargo test --locked -p qk-engine` で検証します。ブラウザの試し対局に影響する場合は `mise run --skip-tools wasm` の後に `node rules/trial-check.mjs` を実行してください。
