<script lang="ts">
  import { features, pageEnabled } from './features'
  import { route } from './app'
  import BotSdk from './play/BotSdk.svelte'
  import AssemblyScriptGuide from './rules/events/AssemblyScriptGuide.svelte'
  import Card from './Card.svelte'
  const topics = [
    ['start', '対局を始める'],
    ['study', '手を考える'],
    ['review', '振り返る'],
    ['rules', 'ルールを作る'],
    ['assemblyscript', 'AssemblyScript の書き方'],
    ['bot-sdk', 'bot SDK'],
    ['book', '記録の違い'],
  ].filter(([key]) => pageEnabled('guide/' + key))
  $: topic = topics.find(([slug]) => slug === $route[1])?.[0] ?? 'start'
  const modes = [
    [
      'ホームのbot対局',
      'ログイン中に公式botを選ぶとレート戦になります。非レート戦でも、正しく出した素数は終局後に「実戦で出した素数」に加わります。',
      '/',
      'ホーム',
    ],
    [
      '自作ルールの部屋',
      '十進数の記録を有効にした卓では、自分の出した数が「自己申告」として残ります。「実戦で出した素数」や「新種発見」には含めません。',
      '/rules',
      'ルールとプリセット',
    ],
    [
      '学習・指し直し',
      '図鑑に「学習」として記録します。「実戦で出した素数」や「新種発見」には含めず、図鑑の達成率にも反映しません。',
      '/learn',
      '今日の学習',
    ],
    [
      'ルールの試し対局',
      '試し対局はサーバーで行い、接続が切れると終了します。対局履歴や図鑑、成績には入りません。',
      '/rules/compose/standard',
      '試し対局の設定',
    ],
    [
      '素数判定',
      '個別に判定した数は「調べた」として記録します。素数を調べたり、候補や因数として見つけたりしただけでは「実戦で出した素数」に含めません。',
      '/math',
      '素数判定',
    ],
    [
      '対面の数譜',
      '対局支援で記録した手は、本人が承認すると図鑑に「対面」として残ります。「実戦で出した素数」や「新種発見」には含めず、対局レートにも影響しません。',
      '/math/live',
      '対局支援',
    ],
  ].filter(([, , path]) => pageEnabled(path))
  let mode = 0
</script>

<div class="page guide">
  <h1>使い方</h1>
  <nav class="tabs" aria-label="使い方を選ぶ">
    {#each topics as [key, name]}
      <a
        href={'#/guide/' + key}
        class:active={topic === key}
        aria-current={topic === key ? 'page' : undefined}
      >
        {name}
      </a>
    {/each}
  </nav>
  {#if topic === 'start'}
    <section class="stack">
      <h2>最初の1局</h2>
      <p>
        札を出す順に選びます。たとえば場が83なら、9、7の順に選んで「出す」を押します。札の枚数が同じで、83より大きい素数です。
      </p>
      <div class="example">
        {#each ['8', '3'] as card}<Card {card} size={44} />{/each}
        <span>に</span>
        {#each ['9', '7'] as card}<Card {card} size={44} />{/each}
        <span>で返す</span>
      </div>
      <p>
        手番の最初に1枚引けます。返す手がないときはパスできます。自分以外が全員パスしたら場が流れ、また自分から。手札を先になくした人が勝ちです。
      </p>
      <div class="row">
        {#if features.learn}<a href="#/learn/tutorial">実際に札を出して覚える</a>{/if}<a href="#/">
          ホームで入門botを選ぶ
        </a>
      </div>
    </section>
    <section class="stack">
      <h2>友達と同じ卓へ</h2>
      <p>
        ホームの「部屋を作る」で待合室を開き、「設定を変更」からルール、人数、持ち時間、公開範囲を決めます。招待制ならリンクを渡す相手に注意してください。公開部屋には空席があればホームから入れます。
      </p>
      <p>
        「設定を変更」で公式プリセットを選び、配札やデッキを変えたいときは「ルールを調整」を開きます。保存済みの部屋テンプレートは、設定画面の上部から選べます。ほかの人が参加中でもルールだけを読み込めます。
      </p>
      <p>
        全員の準備ができたらホストが「対局開始」。途中で接続が切れたときはホームの参加中の部屋から戻れます。切断中も時計は進みます。
      </p>
      <div class="row">
        <a href="#/play">ロビーへ</a><a href="#/settings/home">よく使う機能をホームに置く</a>
      </div>
    </section>
    <section class="stack">
      <h2>実物の札で遊ぶとき</h2>
      <p>
        素数判定では、数を入力するとすぐに結果が出ます。「6 = 2 ×
        3」のように式を入力すると、合成数出しを検算できます。大会で判定だけを見せるときは「詳細を表示」をオフにします。入力が終わってから判定したいときは「リアルタイムモード」をオフにします。
      </p>
      <p>
        対局支援では、判定するたびに時計が切り替わります。手動にする場合は、開始前に自動切り替えをオフにします。「審判+記録」のフル数譜モードでは引いた札も記録できます。初期手札を控えない場合は、終局後に最後の人の残った札を入力します。
      </p>
      <p>
        会場へ行く前に、対局支援でオフライン判定に必要なファイルの保存状況を確認してください。別端末への共有と分析には通信が必要です。
      </p>
      <a href="#/math/live">対局支援を開く</a>
    </section>
  {:else if topic === 'study'}
    <section class="stack">
      <h2>同じ手札で別の手を考える</h2>
      <div class="example">
        {#each 'Q22357X' as card}<Card {card} size={36} />{/each}
      </div>
      <p>
        7枚のうち、Qと2枚の2と3で「12 = 2² ×
        3」を作れます。場に残るのはQの1枚。手元に5・7・Xを残せます。
      </p>
      <ol>
        <li>
          <a href="#/math/hand/Q22357X">
            この手札で探す
          </a>を開き、「1手の上限枚数」を1枚に変えて「探す」を押します。
        </li>
        <li>
          「出せる数」の「場の数」に「T」を入力して、10より強い初手を探します。「革命中」を選ぶと大小が逆になります。
        </li>
        <li>
          通常時の12の行で「3枚」を選び、残った札を確認します。次に場が空になったときの出し方も試せます。
        </li>
      </ol>
      <div class="row">
        {#if features.learn}<a href="#/learn/plan/57X">残りの3枚を組み切る</a>{/if}<a
          href="#/math/check/Q%3D2%5E2*3"
        >
          式を検算する
        </a>
      </div>
    </section>
    <section class="stack">
      <h2>札の読み方</h2>
      <p>
        A・T・J・Q・Kは順に1・10・11・12・13。QKは2枚で1213です。Xをほかの札と組み合わせると0〜13を指定できます。数の先頭は0にできません。
      </p>
      <p>
        標準ルールではXの1枚出しと式なしの57（グロタンカット）で、相手に手番を渡さず場が流れます。同じ人がXの1枚出しを3回続けると失格です。式なしの1729ではラマヌジャン革命が起きます。
      </p>
      <div class="row">
        <a href="#/math/lookup/6X7">6X7で素数になる宣言</a>{#if features.learn}<a
            href="#/learn/arrange/JKQ"
          >
            絵札の並べ替え
          </a><a href="#/learn/recall">手札から出す練習</a>{/if}
      </div>
    </section>
  {:else if topic === 'review'}
    <section class="stack">
      <h2>あの手の直前へ戻る</h2>
      <ol>
        <li>
          <a href="#/history">
            対局履歴
          </a>で札、数、式などから気になる手を探し、「直前から考える」を選びます。
        </li>
        <li>相手の札を伏せたまま次の手を考え、「次の手と候補を見る」で本譜と比べます。</li>
        <li>
          「この局面の候補」で手を選ぶと、使う札と理由が切り替わります。「この手を試す」で、本譜を残したまま続きを指せます。
        </li>
        <li>
          知識の範囲による違いは「5段階の候補を見比べる」で確認できます。表の数字は各段階での候補順です。横線は候補外を表します。
        </li>
      </ol>
      <p>
        「本譜の次の手」には、並べ替えて作れる素数や誤宣言の理由などの解説が付きます。「次の手を隠して考える」を解除すると、「対局の流れ」の数譜でも各手の解説を読めます。
      </p>
      <p>
        「この局面から指し直す」で「そのまま指す」を押すと、ほかの席をbotに任せて続きを指せます。
      </p>
      <div class="row">
        <a href="#/history/all">すべての対局</a>{#if features.learn}<a href="#/learn/revisit">
            実戦の復習
          </a>{/if}{#if features.stats}<a href="#/stats/numbers"> 成績・戦術 </a>{/if}
      </div>
    </section>
  {:else if topic === 'rules'}
    <section class="stack">
      <h2>プリセットを選ぶ</h2>
      <p>
        <a href="#/rules">
          ルールとプリセット
        </a>で、編集したい作品のバージョンを選んで「開く」を押します。作品名、作者、説明で検索できます。
      </p>
      <p>
        「基本設定」で配札やデッキ、図鑑への自己申告、仮配札で復元する情報を設定します。素数と半素数をどちらも出せるようにするには、「数の判定」で両方にチェックを入れます。
      </p>
      <p>
        「基本設定」の「追加の設定」では、キーか初期値を入力すると次の空欄が現れます。「イベント」で実行のタイミングを選び、ルール名をドラッグするか、ルール名にフォーカスして上下キーを押すと、実行順を変えられます。
      </p>
      <p>
        「ボタン・表示」で操作を選び、入力欄を開くと、札の宣言値や因数の繰り返しを設定できます。局面に合わせて複数の操作や表示を切り替えるには、グループにまとめて表示条件を指定します。
      </p>
      <p>
        関数の選択欄で「新規作成...」を選ぶと、必要な型のひな形を作れます。「コード」でTOMLとAssemblyScriptを編集できます。
        <a href="#/guide/assemblyscript">
          AssemblyScript の書き方
        </a>で、組み込みオブジェクトや関数を調べられます。
      </p>
      <h2>同じ配札で比べる</h2>
      <p>
        <a href="#/rules/compose/standard">
          素数大富豪（標準）
        </a>で「コード」を開き、「編集するファイル」から cut.ts
        を選び、57を別の数に変更します。「試し対局を始める」を押し、同じ人数と配札番号で変更前後を比べてください。
      </p>
      <p>
        ダウトでは、札を伏せる処理と公開する処理を doubt.ts
        に書いています。視点を切り替えると、相手や観戦者に何が見えるか確認できます。
      </p>
      <h2>botを作って公開する</h2>
      <p>
        <a href="#/bots">
          bot編集
        </a>で公式プリセットか公開プリセットの版を選び、戦略を編集します。使える関数は<a
          href="#/guide/bot-sdk"
        >
          bot SDK
        </a>で確認できます。「ビルドする」を押し、「コードを公開する」で作品名を付けます。別の名前で公開すると、同じプリセット用に複数のbotを作れます。
      </p>
      <p>
        待合室の「対局するbot」で作品名と作者を選び、「botを追加」を押します。公開botは非レート卓で使えます。
      </p>
      <h2>botと試し対局する</h2>
      <p>
        「席とbotを設定」で「席1以外をbotに」を選び、「試し対局を始める」を押すと、席1を自分で操作できます。
        botの手を戻すと自動進行が止まります。手順を確認したら「botを再開」を押します。
      </p>
      <p>
        戦略を編集したら「2人で新旧を比較」を選びます。比較用botには最初に開いた戦略が入っています。
        「botで連戦する」を押すと、同じ配札で席を入れ替えて対局し、1位率と平均順位を比べられます。
        結果を残したい場合は「編集に戻る」の前にCSVを書き出してください。
      </p>
      <h2>保存して続きを作る</h2>
      <p>
        公式やほかの人の作品を編集して「保存」を押すと、自分の公開プリセットとして名前を付けられます。公開すると、TOML
        とルールのソースも全員が読めます。
      </p>
      <p>
        自分の作品は同じ名前で保存すると新しい版が加わります。旧版から編集しても最新版に続く版になります。公開されるのは最新10版です。別の作品にするには、名前を変えてください。
      </p>
      <p>
        公開せずに残すには「ファイル」から「この端末に下書き保存」を選びます。下書きは1件で、プリセット一覧から開けます。複数残す場合は「一式を書き出す」を使います。
      </p>
      <h2>仲間と遊ぶ</h2>
      <p>
        「オンラインで遊ぶ」で部屋を作れます。待合室では「設定を変更」の「自作・公開から選ぶ」で、この端末の下書きや公開作品の版を選んで保存します。自作プリセットの卓は非レート戦で、botも参加できます。
      </p>
    </section>
  {:else if topic === 'assemblyscript'}
    <AssemblyScriptGuide />
  {:else if topic === 'bot-sdk'}
    <BotSdk />
  {:else if features.stats}
    <section class="stack">
      <h2>「実戦で出した素数」とは？</h2>
      <p>
        素数大富豪系の公式プリセットを既定のルールで使い、登録した人が自分で正しく出した素数です。同じ素数は何度出しても1種類と数えます。
      </p>
      <p>
        自分の記録に新しく加わった素数は、対局結果の「初めて出した素数」に並びます。サイト全体でも初めてなら、図鑑に「新種発見」として記録されます。
      </p>
      <p>
        <a href="#/stats/awards">
          実績
        </a>の「新種発見」では、公式プリセットのルールを調整した対局も含めて判定します。
      </p>
      <div class="panel stack">
        <label class="field">
          数との出会い方<select bind:value={mode}>
            {#each modes as item, i}<option value={i}>{item[0]}</option>{/each}
          </select>
        </label>
        <p aria-live="polite">{modes[mode][1]}</p>
        <a href={'#' + modes[mode][2]}>{modes[mode][3]}へ</a>
      </div>
      <p>
        ゲストの記録は同じブラウザでその日のうちに新規登録すると引き継げます。区切りは日本時間の午前0時です。既存アカウントへのログインでは統合されません。
      </p>
      <div class="row">
        <a href="#/stats/book">素数図鑑</a>
        <a href="#/stats/pairs">2枚以下の素数</a>
      </div>
    </section>
  {/if}
  <hr />
  <small>
    「機能を探す」はメニューまたはCtrl / ⌘ + Kから開けます。札や式を入力して移動できます。
  </small>
</div>

<style>
  .guide {
    max-width: 800px;
    margin-inline: auto;
  }
  section,
  .panel {
    gap: 12px;
  }
  .example {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 4px;
  }
  .example span {
    padding-inline: 4px;
  }
  ol {
    padding-inline-start: 24px;
    margin: 0;
  }
  li + li {
    margin-top: 12px;
  }
  select {
    max-width: 100%;
  }
</style>
