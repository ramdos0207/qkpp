# API 契約テスト

[テストの仕組み](README.md) を確認し、[OpenAPI 定義](../../docs/openapi.yaml) と `contract.cjs` を合わせて更新してください。

- WebSocket 操作を追加するときは `x-websocket.operations` と `ClientMessage` の列挙に反映し、実際の要求から成功応答までを通すテストを追加します。
- エラーや更新通知の形式を変えたら、それらを発生させる操作と返却内容も検証してください。
- テストは一時ディレクトリと専用サーバーを使います。既存の DB やアプリ設定を引き継がない構成を保ってください。

リポジトリのルートで `mise run --skip-tools contract` を実行します。
