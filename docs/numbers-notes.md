# 素数判定・学習の確認メモ

## 重要

- 共通の Rust クレートをサーバーとブラウザの Web Worker で使う。標準11枚で作れる数を含む 3317044064679887385961981 未満は決定的 Miller–Rabin 判定。それ以上は固定32底の強擬素数検査を行い、判定画面に確率的判定である旨を表示する。分解は Brent 型 Pollard の ρ 法に演算量の上限を置き、完了できない場合は部分的な因数を確定結果として出さない。
- 判定ツールの入力は展開して64桁、ジョーカー3枚まで。全置換を試し、先頭の0は除外する。作り方はジョーカーを含まない分け方を全件、64件ごとに表示。図鑑番号は整数商で区間をまとめる篩で100億まで厳密に数える。
- 手札の候補は手札32枚まで、場の枚数1〜11枚を指定する。合成数の右辺は残りの札で作り、同じ値には代表例1つを出す。1024件または探索上限に達したら部分結果と明示する。
- 対面記録は記録係が数譜上の名前とアカウントIDを結び、本人の承認後に図鑑へ「対面」で記録する。自己申告で取り込んだ記録も区別する。認証済みのオンライン対局とレートは更新しない。数譜の各手の値や式を再検算するが完全な配札と手番の整合性は証明しない。
- 作問の必勝判定と応手はサーバーの対局エンジン。同じ公式ルールで相手1人、手番は作問者側から始める。現在は場と山札を含め合計16枚以内。大きすぎる局面は検証を拒否する。検証結果を本人と局面に紐付け、必勝を確認したものだけ公開。下書きは端末に保存。想定手順は自由記述。実際にCPUに勝てば別解も正解。
- 問題と解答者のレートはそれぞれ Elo 方式。ユーザー作品の初期値1200、K=32。問題ごとの初めての勝敗のみ反映。解答の表示は負け扱い。自己作品のレート更新なし。
- タイムアタックとデイリーチャレンジは毎手、場が空の状態で11枚を出し切る。1枚引くと3秒、誤宣言は10秒加算して札を戻す。サーバーで時刻と合法性を確認する。日付は日本時間0時に切り替える。デイリーの配札と追加の山札の順序は全員共通。どちらも手札を素数に分け切れる配札を生成する。得点は最速記録。学習で出した数はHNPと新種発見に含めない。

## 通常

- 素数判定は端末計算が初期値。履歴はID別にこの端末へ100件。掛け算は * または ×、指数は ^ で入力し、画面では上付きで表示。A〜Kは札として10進に展開する。ジョーカーを含む数の結果は宣言値を左から表示する。
- 対面時計は手番ごととフィッシャー加算を用意。全画面、別タブまたは別端末へのリンクで時計と判定だけをミラーできる。URLは推測困難な値。別端末向けミラーは最終更新から1時間、サーバーのメモリー上だけで保持する。
- 公式の練習問題は終局までの手順を Rust でテスト。初級はQK、57、ドロー、合成数出し、指数、上級は誤宣言と手札全体を使う別解を扱う。
- 10問の体験チュートリアルと暗記練習の履歴は端末ごとに保存する。1001チェックは右から3桁ずつ交互に足し引きする。7・11・13の倍数を判別でき、すべて通っても素数は確定しない。

## 参照した資料

- [素数大富豪普及協会のルール](https://primeqk.themedia.jp/pages/4500251/rules) を体験チュートリアルの手番、57、1729、合成数出しの確認に使用。
- [green+「素数大富豪の実力をランクマッチで表す」](https://greenplus.hatenablog.com/entry/2026/07/16/224120) を難度設計に使用。2枚出しと57から、偶数を使い切る組み方、絵札の切り札、手札を増やす判断の順に扱う。
- [東工大素数大富豪同好会「素数大富豪の第三歩」](https://qk-titech.hatenablog.com/entry/2021/03/30/123700) と [アジマティクスの入門記事](https://www.ajimatics.com/entry/2017/04/29/010952) を「何を残すか」の練習と出題の参考にした。
- [1001チェックの解説](https://primedaifugo.fandom.com/ja/wiki/1001%E3%83%81%E3%82%A7%E3%83%83%E3%82%AF) を暗算教材の参考にした。
- [Sorenson & Webster, Strong Pseudoprimes to Twelve Prime Bases](https://arxiv.org/abs/1509.00864) を決定的判定の適用範囲に使用。

## API

`POST /api/math` には `{op,input,offset?,count?}` を送る。数はすべて10進文字列。応答の data は次の通り。

| op | 用途 | data |
| --- | --- | --- |
| number | 数字・札を調べる | number, prime, probable, index, tags, recipes, total, factors, previous, next。Xを含む場合は matches の各項に number と values |
| info | 図鑑、作り方のページ取得 | number と同じ、factors, previous, next は省略。offset は0始まり |
| prime | 簡易判定 | prime |
| check | 合成数出しの式を検算 | number, product, valid, parts, invalid |
| hand | 手札から count 枚で出す候補 | moves, joker, partial |

WebSocket 操作の data は以下。

| op | パラメーターと動作 |
| --- | --- |
| math.mark | number, kind（lookup / learn / factor）, factors? で図鑑に記録。素因数は異なるものを1回ずつ |
| math.preview | text の数譜を確認し、対局者名から行数・記録対象へのマップを返す |
| math.import | text, title, name で自分の自己申告を登録 |
| math.record | text, title, members（対局者名からIDへのマップ）で承認を依頼 |
| math.inbox / math.records | 未承認の記録／本人が関係する記録の一覧 |
| math.decide | id, approve（真偽値）で本人が承認または辞退 |
| math.cast | frame, key? を送信。初回にkeyが返る。key, close=trueで終了 |
| math.screen | key でミラー情報を取得 |
| learn.catalog | items（作品一覧）、today（本日の問題ID）、rating、solved |
| learn.start | id, restart? で詰めに挑戦または再開 |
| learn.puzzle | id で挑戦中の状態を取得 |
| learn.move | nonce, action（対局と共通）で手を提出しCPUの応手を計算、ticketを返す |
| learn.verify | position（局面エディタと共通）を検証、ticketを返す |
| learn.poll | ticket で計算結果を確認、完了時に ready=true、検証なら proof を返す |
| learn.apply | ticket で手と応手を反映。局面のリビジョンが変化している場合は拒否 |
| learn.reveal | nonce で解答を開示 |
| learn.publish | ticket, title, collection, intended で検証済みの問題を公開 |
| learn.vote | id, score（1〜5）で解答後に評価 |
| learn.scores | daily（真偽値）で記録一覧を選択 |
| learn.race | daily で11枚配札と計測を開始 |
| learn.draw | daily, id, step で1枚引く |
| learn.play | daily, id, step, action で札を出す |
