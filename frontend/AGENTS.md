# フロントエンド

## 実装
- 見た目に関わる操作をする際は必ず [docs/design.md](../docs/design.md) を全文読み、そのルールに従ってください。
- Svelte 5 と TypeScript を使います。ハッシュルーティングは `src/App.svelte`、通信は `src/app.ts`、環境設定は `src/preferences.ts` を確認してください。
- 色・文字サイズ・角丸には `src/base.css` の CSS 変数を使い、共通のボタンやフォーカス表示を再利用してください。札は `src/Card.svelte` を使い、画面上の用語は「札」「場」「卓」に揃えます。
- 公式プリセットの生成元は `rules/presets/` と `src/rules/events/` です。生成物 `rules/events.json` の更新方法は [rules のガイド](../rules/AGENTS.md) を参照してください。
- 素数大富豪に最適化した実装を入れても構いませんが、プレイ画面や設定画面は素数大富豪以外のゲームでも壊れないように実装してください。

## 確認

`test:browser` はファイル内も最大4並列で実行します。新しいテストも `import { test, expect } from './fixtures'` でワーカー専用の一時サーバーを使い、他のケースの実行順やデータに依存させないでください。直列で再現するには `--workers=1` を指定します。

1. Svelte・TypeScript の実装を変えたら `npm --prefix frontend run check` で診断を確認します。
2. `npm --prefix frontend run test:e2e -- tests/play.spec.ts --list` でケース名と行番号を調べられます。純粋な関数だけのテストは `npm --prefix frontend run test:e2e -- tests/play.spec.ts -g 'Timer warnings'` のようにビルドなしで実行できます。
3. 画面や API を使うケースには一時サーバー付きの `test:browser` を使います。初回や `math/` の変更後は `mise run --skip-tools wasm`、初回や画面・Wasm・機能フラグの変更後は `npm --prefix frontend run build` を実行します。[VITE_FEATURES](../docs/dev.md#フロントエンドの機能フラグ) はビルドとテストで揃え、対象がスキップされていないか確認します。
4. 操作の確認は `npm --prefix frontend run test:browser -- tests/navigation.spec.ts -g 'header links'` のように絞ります。特に `play`、`platform`、`numbers`、`event-presets` はファイル単位で長くかかります。ファイル名は部分一致するので `tests/` から指定し、関連するケースを一度の起動にまとめます。
5. レイアウトは `QK_LAYOUT_PATHS=/settings/display npm --prefix frontend run test:browser -- layout.spec.ts -g accessibility` で変更画面を確認します。[複数画面の指定方法](../docs/dev.md#テスト) も参照してください。共通レイアウトの変更では指定を外して全画面を確認します。幅 360px、768px の前後、PC 幅での表示と操作、文字や札の拡大、配色、キーボード操作は関連ケースで足りない部分を補います。
