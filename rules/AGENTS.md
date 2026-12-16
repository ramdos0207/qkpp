# 公式ルールと配布用データ

[名前付きルールの書き方](README.md) と [エンジンの仕様](../docs/engine-notes.md) を参照してください。公式ルールの関数は `assembly/main.ts`、ブラウザ用のお手本は [examples.js](../frontend/src/rules/examples.js) が変更元です。

1. 変更元を編集し、`mise run --skip-tools rules` で再生成してください。生成先は `rules/official.wasm`、`frontend/src/rules/builtins.json`、`frontend/src/rules/system-parts.json` です。これらは直接編集せず、生成後の差分をソースと一緒に含めます。
2. `npm --prefix rules test` で生成した JSON の再現性と公式ルールの判定を確認してください。判定を変えたら `main.test.mjs` に対応する例を追加します。
3. エンジンは `official.wasm` をビルド時に取り込みます。再生成後に `mise run --skip-tools wasm`、続いて `node rules/trial-check.mjs` でブラウザ用エンジンの動作を検証してください。

利用者が入力したソースはブラウザ内でコンパイルします。
