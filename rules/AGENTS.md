# 公式ルールと配布用データ

[ルールの書き方](README.md) と [エンジンの仕様](../docs/engine-notes.md) を参照してください。変更元は [TOML と AssemblyScript](presets/) および [カタログ](../frontend/src/rules/events/catalog.js)・[コンパイラ](compiler/) です。

1. 変更元を編集し、`mise run --skip-tools rules` で `rules/events.json` を再生成してください。生成した JSON は直接編集せず、変更元と一緒に含めます。
2. `npm --prefix rules test` で再現性を、[エンジンの該当テスト](../engine/AGENTS.md) で公式の判定を確認してください。判定を変えたら `engine/tests/events.rs` や `frontend/scripts/event-presets.mjs` に例を追加します。
3. エンジンは `events.json` をビルド時に取り込みます。再生成後に一時サーバーで [該当する試し対局](../docs/dev.md#テスト) を検証してください。SDK やコンパイラなど全体に影響する変更では試し対局を全件実行します。

利用者のソースは専用サービスでコンパイルします。公式ビルドと共通の `compiler/compile.js`、`compiler/compile-bot.js` を使い、ブラウザからはビルドIDで利用します。通信や保存の変更時は `mise run --skip-tools contract` でも確認してください。
