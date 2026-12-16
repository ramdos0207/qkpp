<script lang="ts">
  import { route } from './app'
  import { activeRules, systemRules, preset, presets, type Preset } from './rules/types'
  import Card from './Card.svelte'
  const topics = [
    ['start', '対局を始める'],
    ['study', '手を考える'],
    ['review', '振り返る'],
    ['rules', 'ルールを作る'],
    ['book', '記録の違い'],
  ]
  $: topic = topics.find(([slug]) => slug === $route[1])?.[0] ?? 'start'
  let base: Preset = 'standard'
  $: config = preset(base)
  $: parts = activeRules(config)
  const modes = [
    [
      'ホームのbot対局',
      'オンライン対局です。非レートでも、正しく出した素数が終局後に対象になります。',
      '/',
      'ホーム',
    ],
    [
      '自作ルールの部屋',
      '「プレイで使う」から実際に対局した場合、指定デッキやbot戦でも対象です。数を宣言しないゲームは対象外です。',
      '/rules',
      '名前付きルール',
    ],
    [
      '学習・指し直し',
      '学習で出会った数として区別します。HNPや新種発見、図鑑の達成率には含めません。',
      '/learn',
      '今日の学習',
    ],
    [
      'ルールの試し対局',
      '「配って試す」と「bot同士で試す」は端末内の試行です。対局履歴や図鑑、成績には入りません。',
      '/rules/compose/standard',
      '試し対局の設定',
    ],
    [
      '素数判定',
      '個別に判定した数は「調べた」記録です。候補を眺めたり、因数として見つけたりしてもHNPにはなりません。',
      '/math',
      '素数判定',
    ],
    [
      '対面・数譜の取り込み',
      '確認済みの対面記録と自己申告は区別されます。どちらもHNPや新種発見、対局レートには含めません。',
      '/math/import',
      '数譜を取り込む',
    ],
  ]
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
        <a href="#/learn/tutorial">実際に札を出して覚える</a><a href="#/">ホームで入門botを選ぶ</a>
      </div>
    </section>
    <section class="stack">
      <h2>友達と同じ卓へ</h2>
      <p>
        ホームの「部屋を作る」で待合室を開き、「設定を変更」からルール、人数、持ち時間、公開範囲を決めます。招待制ならリンクを渡す相手に注意してください。公開部屋には空席があればホームから入れます。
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
        会場へ行く前に「対局支援」で「通信がない会場で使う」を開き、端末の準備を確認します。当日は記録係が名前と時計を設定し、宣言を判定してから記録します。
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
          </a>を開き、場に出す枚数を1枚に変えて「探す」を押します。
        </li>
        <li>
          場の数に「T」を入力して、10より強い手を探します。「革命中」を選ぶと大小が逆になります。
        </li>
        <li>
          通常時の12の行で「3枚」を選び、残った札を確認します。次に場が空になったときの出し方も試せます。
        </li>
      </ol>
      <div class="row">
        <a href="#/learn/plan/57X">残りの3枚を組み切る</a><a href="#/math/check/Q%3D2%5E2*3">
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
        標準ルールではXの1枚出しと式なしの57で、相手に手番を渡さず場が流れます。式なしの1729では革命が起きます。
      </p>
      <div class="row">
        <a href="#/math/lookup/6X7">6X7で素数になる宣言</a><a href="#/learn/arrange/JKQ">
          絵札の並べ替え
        </a><a href="#/learn/recall">手札から出す練習</a>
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
          「5段階の候補を見比べる」を開き、「この手番を比較する」を押します。表の数字は各段階での候補順です。横線は候補外で、その手が反則という意味はありません。
        </li>
        <li>
          気になる行を選んで「選んだ手を卓で試す」を押します。本譜の配札から別の続きが試せます。
        </li>
      </ol>
      <p>
        「この対局の配札でルールを試す」では、ルールを変えたときに最初に結果が変わる手を調べられます。
      </p>
      <div class="row">
        <a href="#/history/notes">局面のしおり</a><a href="#/learn/revisit">実戦の復習</a><a
          href="#/stats/numbers"
        >
          成績・戦術
        </a>
      </div>
    </section>
  {:else if topic === 'rules'}
    <section class="stack">
      <h2>空のゲームに何を足すか</h2>
      <p>
        <a href="#/rules/compose/empty">
          空のゲーム
        </a>では好きな札を好きな枚数だけ出せます。まずは「同じ枚数で返す」だけを加えて配ってみましょう。
      </p>
      <div class="stack panel">
        <label class="field">
          お手本を選ぶ<select bind:value={base}>
            {#each Object.entries(presets) as [id, label]}<option value={id}>{label}</option>{/each}
          </select>
        </label>
        <h3>基本ルール {parts.length}件</h3>
        {#each parts as id}
          <details>
            <summary>{systemRules[id].name}</summary>
            <p>{systemRules[id].description}</p>
          </details>
        {/each}
        <small>
          1組のXは{config.jokers}枚。{base === 'classic'
            ? '全員に配り切ります。'
            : base === 'beginner'
              ? '偶数札を半分に減らし、誤宣言では1枚引きます。'
              : base === 'semiprime'
                ? '出せる数の種類に半素数を指定します。'
                : '11枚ずつ配り、誤宣言では使った札の枚数だけ引きます。'}
        </small>
        <a href={'#/rules/compose/' + base}>この構成を編集する</a>
      </div>
      <p>
        不足分だけを加えると、現在の設定値が残ります。デッキや設定値もお手本とそろえるには「この構成で組み直す」を選びます。
      </p>
    </section>
    <section class="stack">
      <h2>1か所ずつ変えて試す</h2>
      <p>
        「条件例」「設定例」で処理を差し替えるか、「コード」からAssemblyScriptを編集できます。変更前と後の両方で「bot同士で試す」を開き、人数、強さ、配札番号を同じにすると、手順が変わったところから指せます。
      </p>
      <p>
        自分で試すなら「配って試す」、対局履歴や図鑑に残すなら「プレイで使う」を選びます。自作ルールの卓は非レートです。
      </p>
      <a href="#/rules/named">名前付きルールを作る</a>
    </section>
  {:else}
    <section class="stack">
      <h2>どの数がHNPになる？</h2>
      <p>
        登録した人がオンライン対局で初めて正しく出した素数がHNPです。サイト全体で初めてなら新種発見です。結果は終局時に確定します。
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
        <a href="#/stats/book">素数図鑑</a><a href="#/stats/pairs">2枚素数表</a><a
          href="#/stats/goals"
        >
          覚えたい数
        </a>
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
  details p {
    margin-top: 4px;
  }
</style>
