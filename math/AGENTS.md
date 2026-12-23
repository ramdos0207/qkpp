# 数の計算（qk-math）

- [数と学習の仕様](../docs/numbers-notes.md) で対象機能の入力上限と判定方法を確認してください。素数判定・因数分解は `src/primes.rs`、手札探索は `src/hand.rs`、計算の振り分けは `src/tools.rs` です。
- ネイティブと Wasm で同じ入力から同じ JSON が得られるようにします。JavaScript の安全な整数範囲を超えうる値は 10 進文字列で渡してください。
- 計算量の上限に達したときの扱いをテストしてください。未完了の因数分解を確定結果として返さず、候補探索の部分結果は区別できるようにします。
- Wasm の入出力を変えたら `src/wasm.rs` と [ブラウザの Worker](../frontend/src/numbers/math.worker.ts) の関数名・バッファ長・エラー処理を照合してください。

`cargo test --locked -p qk-math` で検証します。ブラウザへの影響は [フロントエンドの手順](../frontend/AGENTS.md) で Wasm と画面を再ビルドし、`numbers.spec.ts` の該当ケースを `-g` や行番号で指定して確認してください。
