# フロントエンド

## 実装
- 見た目に関わる操作をする際は必ず [docs/design.md](../docs/design.md) を全文読み、そのルールに従ってください。
- Svelte 5 と TypeScript を使います。ハッシュルーティングは `src/App.svelte`、通信は `src/app.ts`、環境設定は `src/preferences.ts` を確認してください。
- 色・文字サイズ・角丸には `src/base.css` の CSS 変数を使い、共通のボタンやフォーカス表示を再利用してください。札は `src/Card.svelte` を使い、画面上の用語は「札」「場」「卓」に揃えます。
- 公式プリセットの生成元は `rules/presets/` と `src/rules/events/` です。生成物 `rules/events.json` の更新方法は [rules のガイド](../rules/AGENTS.md) を参照してください。
- 素数大富豪に最適化した実装を入れても構いませんが、プレイ画面や設定画面は素数大富豪以外のゲームでも壊れないように実装してください。

## 確認

1. `npm --prefix frontend run check` で型と Svelte の診断を確認します。
2. ブラウザテストの前に `npm --prefix frontend run build` で本番ビルドを作ります。初回や `math/` の変更後は、ビルドに先立って `mise run --skip-tools wasm` で数の計算用 Wasm を更新してください。
3. 変更に対応する `frontend/tests/` のテストを実行します。レイアウトなら `npm --prefix frontend run test:browser -- layout.spec.ts` です。このコマンドはビルド済みの画面と一時サーバーを使います。
4. UI を変えたら、幅 360px、768px の前後、PC 幅で表示と操作を確認してください。文字や札の拡大、配色の変更、キーボード操作でも内容が読めて操作できるか確認します。
