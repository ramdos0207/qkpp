# QK++ の開発ガイド

QK++ は「素数との出会い」をコンセプトにした、素数大富豪をはじめとするゲームの総合プラットフォームです。

## 作業を始める前に

- 変更するディレクトリの `AGENTS.md` も読んでください。複数にまたがる場合はそれぞれの指示を適用します。

| 作業先 | 担当 |
| --- | --- |
| [frontend](frontend/AGENTS.md) | Svelte の画面、端末内の処理、ブラウザテスト |
| [backend](backend/AGENTS.md) | HTTP・WebSocket、認証、対局の進行、保存 |
| [engine](engine/AGENTS.md) | 対局状態、ルールの実行、bot、詰めの探索 |
| [math](math/AGENTS.md) | サーバーとブラウザで共用する数の計算 |
| [rules](rules/AGENTS.md) | AssemblyScript の公式ルールと配布用データの生成 |
| [scripts/contract](scripts/contract/AGENTS.md) | API と OpenAPI 定義の整合性テスト |

## 開発と検証

各ガイドのコマンドはリポジトリのルートで実行します。ツールのバージョンとタスク定義は [mise.toml](mise.toml) を参照してください。

- 初回の依存関係の準備は `mise run --skip-tools setup`、開発サーバーの起動は `mise run --skip-tools dev` です。起動前に `DATABASE_URL` が開発用 DB を指しているか、未設定であることを確認してください。
- 仕様や操作を変えたら、関連するテストとドキュメントも更新してください。

### 作業中のテスト

- 変更した挙動を検証できる最小の範囲から始めます。普段の反復は20秒程度を目安に、各ガイドの例から該当するものを選びます。説明文だけの変更は差分とリンクの確認で十分です。
- 複数の機能にまたがる場合も、関係するテストを組み合わせます。対象が実際に実行されたか確認し、失敗時はそのケースから再実行します。入力が変わっていないビルドや成功済みの検証は繰り返しません。
- 影響範囲を絞れない共通処理の変更や全体検証の依頼では [検証範囲](docs/dev.md#テスト) に合わせて `mise run --skip-tools check` または `mise run --skip-tools verify` を選びます。`verify` は `check` と API 契約、ブラウザ全件を含みます。[CI](docs/dev.md#github-actions) では同じ検証と PostgreSQL 版の API 契約を分割して並列実行します。通常の作業の締めに毎回実行する必要はありません。
- 完了時には実行した検証と、未確認の点を伝えてください。
