<script lang="ts">
  import drawButton from './draw.as?raw'

  const oneCard = `export function onPlay(): void {
  if (action.cards.length != 1) {
    return reject("札を1枚選んでください。")
  }
  action.cards[0].move(field)
  return accept("single")
}`

  const events = [
    ['onStart()', '局の開始時に配札します。先手を決めるには nextTurn で席を指定します。'],
    ['onTurnStart()', '新しい手番が始まるたびに呼ばれます。同じ手番を続ける間は呼ばれません。'],
    ['onPlay()', '「出す」の判定を上から順に実行します。最初の受理か拒否で打ち切ります。'],
    [
      'onTimeup()',
      '時間切れの人が手番の間に処理します。札の選択は空で、同じ手番は続けられません。',
    ],
    [
      'OnLeave(player: Player)',
      '退出した人を受け取ります。先頭は大文字の O です。手番の人とは限りません。',
    ],
    ['onResolve()', '操作の成立、時間切れ、退出の後に、場流しや上がり、終局を判定します。'],
    ['onGameEnd()', '終了した局が games に加わった後、連戦を終えるか決めます。'],
    ['onView()', '対局者や観戦者ごとに札の表裏を決めます。札の移動や状態の書き込みはできません。'],
  ]
  const objects = [
    ['players', '席順の Player の配列です。players[0] が先頭の人です。'],
    ['currentPlayer', '今の手番の人です。次の手番を予約しても、手番が変わるまでは同じ人です。'],
    ['deck', '山札です。deck[0] が一番上の札、deck.length が残り枚数です。'],
    ['discard', '捨て札です。discard[0] が最も古い札です。'],
    [
      'field',
      '場に残った手を古い順に並べたものです。field.length は手の数、field[i][j] は手 i の札 j です。',
    ],
    [
      'action',
      '処理中の操作です。id は操作ID、cards は主な札、allCards は追加の入力も含む札、tag は受理時のタグです。',
    ],
    ['form', '画面の条件を調べるときに、入力途中の操作を action と同じ方法で読めます。'],
    ['viewer', '画面を見る人です。観戦者なら viewer.spectator が真、viewer.player は null です。'],
    ['history', 'この局で確定した操作を古い順に読めます。処理中の操作はまだ含みません。'],
    [
      'games',
      '連戦で終了した局の一覧です。games[i] の history、gameState、players を参照できます。',
    ],
    [
      'params',
      '基本設定の値を読みます。整数は params.int("handSize")、文字列は params.string("refill")、真偽値は params.bool("openHands") です。',
    ],
    ['gameState', '局の間、全員で共有します。革命の有無などを記録できます。'],
    ['turnState', '手番の間だけ残ります。新しい手番で空になります。'],
    ['fieldState', '場から最後の札が離れると空になります。'],
    ['playerState', '手番の人の状態です。ほかの席の値は players[i].state で読み書きします。'],
    ['local', 'ファイルごとに独立した状態です。local.gameState のように上の4種類を使えます。'],
  ]
  const values = [
    [
      'Player',
      'seat は席番号、name は名前、hand は手札、active は手番に参加できるか、disqualified は失格したか、place は順位、state はその人の状態です。',
    ],
    [
      'Card',
      'rank は A〜K が1〜13、X が14です。suit は ♠・♥・♦・♣ の順に1〜4、X とスートなしの数字札は0です。数字札の rank は札に書かれた数です。14の札とXは symbol が「14」か「X」かで区別します。',
    ],
    [
      'card.declared',
      '宣言があれば真です。宣言値を優先するときは card.declared ? card.declaration : card.rank と書きます。',
    ],
    [
      'card.sameAs(other)',
      '同じ局の同じ実物の札を指すか調べます。数字とスートが同じ札を区別できます。',
    ],
    [
      'Play',
      'field[i] の1手です。length は残り枚数、player は出した人、action は元の操作、tag は受理タグ、state はこの手だけの状態です。配札時などは player や action が null になります。',
    ],
    [
      'Action',
      'group("extra") で名前を指定した札、groups("factors") で繰り返し入力の行、int("target") で整数や席番号を読みます。has("target") で未入力と0を区別できます。',
    ],
    [
      'Record',
      'history[i] の1件です。player、action、tag、turn、elapsed（ミリ秒）、nextPlayer と、移動した札と移動元・移動先を記録した moves を読めます。履歴の札は動かせません。',
    ],
  ]
  const commands = [
    [
      'card.move(dest)',
      '札を1枚取り除き、指定した場所の末尾に加えます。移動先は Player、deck、field、discard です。同じ操作で場に置いた札は1手にまとまります。',
    ],
    [
      'deck.shuffle()',
      '山札を混ぜます。random(n) は0以上 n 未満の整数を返します。n は正の整数にします。',
    ],
    [
      'accept(tag)',
      '操作を受理し、変更を onResolve に引き継ぎます。タグは省略できます。札を動かす処理は受理する前に書きます。',
    ],
    ['reject(reason)', '操作を拒否し、操作中の変更を取り消します。理由は省略できます。'],
    ['continueTurn()', '今の手番と turnState を保ちます。追加ボタンの操作ではこれが既定です。'],
    [
      'nextTurn()',
      '次の席の新しい手番を予約します。「出す」が成立したときの既定です。nextTurn(currentPlayer) なら同じ人が新しい手番を始めます。',
    ],
    ['place(player)', 'onResolve で上がった人に順に順位を付け、手番から外します。'],
    [
      'disqualify(player)',
      'onResolve で失格にして手番から外します。player.disqualified が真になり、順位は finish で決めます。',
    ],
    [
      'finish(places)',
      'onResolve で席順の順位を渡して終局します。2人なら finish([1, 2]) で先頭の席が勝ちます。',
    ],
    [
      'finishSeries()',
      'onGameEnd で連戦を終えます。総合順位を指定する場合は finishSeries(places) と書きます。',
    ],
  ]
  const math = [
    [
      'BigInt',
      '大きな整数は BigInt.fromInt(57) や BigInt.fromString("1729") で作ります。四則演算、剰余、比較、n.pow(指数) が使えます。n.toString() で文字列に戻せます。',
    ],
    ['isPrime(n)', 'BigInt の値が素数なら真です。'],
    ['isSemiprime(n)', '同じ素数の2乗を含め、素数2個の積なら真です。'],
    ['gcd(a, b)', '2つの BigInt の最大公約数を返します。'],
  ]

  const topics = [
    'イベント',
    '組み込みオブジェクト一覧',
    '札・手・操作の読み方',
    '組み込み関数と操作',
    '大きな数と素数判定',
  ]
  function jump(index: number) {
    const heading = document.getElementById('assembly-' + index)
    heading?.focus({ preventScroll: true })
    heading?.scrollIntoView()
  }
</script>

<section class="stack">
  <h2>AssemblyScript の書き方</h2>
  <p>
    <a href="#/rules">プリセット一覧</a>から作品を開き、「コード」で編集する
    <code>.ts</code> ファイルを選びます。<code>preset.toml</code> にはルールの実行順やボタンの設定を書きます。
  </p>
  <nav class="row" aria-label="AssemblyScript の目次">
    {#each topics as topic, i}
      <button class="link" on:click={() => jump(i)}>{topic}</button>
    {/each}
  </nav>
</section>
<section class="stack">
  <h2>手番に1回だけ引けるボタンを作る</h2>
  <p>
    <a href="#/rules/compose/minimal">最小構成</a>で「イベント」を開き、「ファイル名」に
    <code>take</code> を入力します。ひな形で「1枚引くボタン」を選び、「ルールを追加」を押すと、次の関数とボタンが登録されます。
  </p>
  <pre><code>{drawButton.trim()}</code></pre>
  <p>
    <code>export function</code> でほかのルールやボタンから呼べる関数を定義します。
    戻り値の型は真偽値が <code>bool</code>、整数が <code>i32</code>、文字列が
    <code>string</code>、値を返さないときは <code>void</code> です。組み込みの名前はそのまま使えます。
  </p>
  <p>
    「ボタン・表示」の「押せる条件」が <code>CanTake</code>、押したときの関数が <code>TakeOne</code> です。
    「ビルドを確認」の後に試し対局で1枚引き、ボタンが押せなくなることを確かめてください。
  </p>
  <p>
    自分でボタンを追加したときは「押したときの関数」で「新規作成...」を選びます。関数名と作成先を決めて「作成して編集」を押すと、関数がボタンに割り当てられ、コードが開きます。「表示条件の関数」と「押せる条件の関数」も同じ手順で作れます。条件のひな形は常に
    <code>true</code> を返すので、判定する式に書き換えてください。
  </p>
</section>
<section class="stack">
  <h2>1枚ずつ出すルールに変える</h2>
  <p>最小構成の <code>play.ts</code> を次の内容に置き換えます。</p>
  <pre><code>{oneCard}</code></pre>
  <p>
    <code>onPlay</code> で <code>return</code>
    だけを書くと、この判定で行った変更が取り消され、次の判定に進みます。すべてのルールが判定を見送ると拒否になります。
    追加ボタンの <code>onClick</code> は、拒否せずに関数を終えると成立します。
  </p>
</section>
{#each [events, objects, values, commands, math] as rows, i}
  <section class="stack">
    <h2 id={'assembly-' + i} tabindex="-1">{topics[i]}</h2>
    {#if rows === events}
      <p>
        「イベント」で呼び出す順番を決めます。各関数は <code>void</code> を返します。 ほかのファイルから関数を呼びたいときは「共通関数の提供元」で実装を1つ選びます。
      </p>
    {:else if rows === objects}
      <p>
        添字は0から始まります。配列を読む前に <code>length</code> を確認してください。
        呼び出しをまたいで値を残すには <code>State</code> を使います。キーと値は文字列で、未設定なら
        <code>""</code> が返ります。
      </p>
    {:else if rows === commands}
      <p>
        札を動かすと残りの札が詰まります。山札から順に引くときは毎回 <code>deck[0]</code> を取ります。
        条件や表示の評価中は札の移動、状態の書き込み、乱数の使用ができません。
      </p>
    {/if}
    <dl>
      {#each rows as [name, description]}
        <div>
          <dt><code>{name}</code></dt>
          <dd>{description}</dd>
        </div>
      {/each}
    </dl>
    {#if rows === values}
      <p>
        札の表裏は <code>onView</code> の中で <code>card.visible</code> で調べ、
        <code>card.show()</code> で表に、<code>card.hide()</code> で裏にします。 試し対局で視点を切り替え、ほかの席と観戦者に見える札を確認してください。
      </p>
    {/if}
  </section>
{/each}
<div class="row">
  <a href="#/rules">プリセット一覧へ</a>
  <a href="#/guide/rules">ルールの作り方</a>
</div>

<style>
  section {
    gap: 12px;
  }
  h2 {
    scroll-margin-top: 16px;
  }
  .row {
    gap: 12px 16px;
  }
  code {
    font-size: var(--sm);
    letter-spacing: 0;
  }
  pre {
    background: var(--surface);
    border-radius: var(--radius);
    padding: 16px;
    white-space: pre-wrap;
    line-height: 1.4;
  }
  dl > div {
    display: grid;
    grid-template-columns: minmax(0, 13rem) minmax(0, 1fr);
    gap: 4px 16px;
    border-bottom: 2px solid var(--line);
    padding-block: 12px;
  }
  dt {
    font-weight: 700;
  }
  @media (max-width: 767px) {
    dl > div {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
