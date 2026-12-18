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
- 変更箇所に応じて各ガイドのテストを実行してください。複数の機能に関わる変更は `mise run --skip-tools check`、書式・Clippy・API 契約・ブラウザまで含めた検証は `mise run --skip-tools verify` を使います。
- 仕様や操作を変えたら、関連するテストとドキュメントも更新してください。完了時には実行した検証と、未確認の点を伝えてください。
