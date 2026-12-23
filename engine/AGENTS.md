# 対局エンジン（qk-engine）

変更前に [ルールと bot の仕様](../docs/engine-notes.md) の該当箇所を確認してください。

- 対局の状態遷移と Wasm 実行は `src/events/mod.rs`、公式卓の手札・検討向けの変換は `src/events/standard.rs`、bot の候補生成は `src/advice.rs`、詰め探索は `src/solve.rs` が入口です。公式ルールの関数は [rules](../rules/AGENTS.md) で管理します。
- 部屋が保存するのは `events::Table` だけです。`Game` は公式卓の数譜・検討用に `Table::record` で組み立てます。各席・観戦者向けの表示（`Table::view`）と区別し、bot の判断に、その席から見えない札の情報を使わないでください。
- 手番や判定を変えたら、同じ配札と操作列で局面を再現できること、過去の数譜やリプレイが当時の挙動を保つことを `engine/tests/` で確認してください。
- ゲームエンジンに特定のゲームだけのad hocな実装を入れるのではなく、ゲームエンジンは汎用性を保ち、個別のゲームのAssemblyScriptで挙動を制御できるようにしてください。

Rust 側は `cargo test --locked -p qk-engine --test events` のように対象の統合テストを選びます。単体テストは `cargo test --locked -p qk-engine --lib trial::` のように絞ります。エンジン全体に影響する場合は `cargo test --locked -p qk-engine` を使います。

試し対局に影響する場合は、一時サーバーで [該当するケース](../docs/dev.md#テスト) を実行してください。
