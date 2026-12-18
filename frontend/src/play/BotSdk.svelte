<script lang="ts">
  import sdk from '../../../rules/bots/sdk.ts?raw'
  import example from '../../../rules/bots/example.ts?raw'

  // Keep parameter names, defaults and return types in sync with the actual SDK.
  const signatures = new Map(
    [...sdk.matchAll(/^export (?:declare )?(?:function|const) ((\w+)[^{\n]*)/gm)].map(
      ([, signature, name]) => [name, signature.trim()],
    ),
  )
  const sections = [
    {
      title: '自席と卓の情報',
      entries: {
        hand: '自分の手札の枚数です。手札の位置は0から始まります。',
        rank: '手札のランクです。A〜Kは1〜13、Xは14です。',
        cardId: '手札の位置を、操作に使う札IDに変換します。',
        width: '直前に場に出た札の枚数です。場が空なら0です。',
        value:
          '自席の表示をJSON Pointerでたどります。例は value("/turn") です。数と真偽値も文字列で返し、配列や未設定の項目は空文字になります。',
        size: '指定した配列の長さです。配列以外は−1です。相手の手札の枚数も size("/hands/1") のように読めます。',
        json: '引数なしで自席の表示、候補番号を渡すと候補の入力をJSONで返します。伏せられた札は「?」です。',
        display: '表示IDと任意の席番号で表示値を探します。見つからなければ空文字です。',
        hasAction: '操作が自席に表示されているか調べます。入力待ちの操作も含みます。',
        enabled: '指定した操作を今の入力で実行できるか調べます。',
        param: 'プリセットの [params] にある値を文字列で返します。未設定なら空文字です。',
        hasPlayRule: 'onPlay に指定したルールIDが登録されているか調べます。',
        deckCount:
          'デッキ全体の指定ランクの枚数です。ランク r は 1 << r、スートなしの数字札はビット0で指定します。',
        revision: '現在の局面番号です。',
        playCount: 'この局で受理された play の回数です。',
        localBotsOnly:
          '対局中の全席が自動選択か調べます。試し対局では比較用を含めた全席がbotか調べます。',
      },
    },
    {
      title: '候補の作成',
      note: 'generate 専用です。候補は合計200件までです。追加した候補は着手時にルールで判定されます。',
      entries: {
        addFormCandidates:
          '表示された操作から候補を作り、追加件数を返します。同じ手番で2回目以降は0です。',
        addCandidate: '操作のJSONを追加し、候補番号を返します。hint に点数を指定できます。',
        addRandomPlay:
          'startBook の後に使います。手札を無作為に n 枚選んで推測の候補を追加し、候補番号を返します。',
        markGuess: '候補に推測の印を付けます。',
        dropLast: '末尾の候補を削除します。次の追加でその番号を再利用します。',
      },
    },
    {
      title: '候補の比較と着手',
      entries: {
        count: '現在の候補数です。候補番号は0から count() − 1 までです。',
        kind: '操作の種類です。出すときは1、引くときは2、パスは3、その他は0です。',
        plan: '候補に付けた点数です。addCandidate の hint や prioritize の値を読めます。',
        used: '式の右辺も含めて使う札の合計枚数です。',
        equation: '因数の入力欄を使う候補か調べます。',
        guess: '推測の印が付いた候補か調べます。',
        candidateWidth: '出す札の枚数です。式では左辺に使う枚数です。',
        candidateHandIndex:
          '出す札の左から pos 番目が、手札のどの位置にあるかを返します。どちらも0始まりで、見つからないときは−1です。',
        candidateValue:
          '出す札で作る数を十進文字列で返します。単独Xは "X"、数にできないときは空文字です。',
        digits: '十進表記の桁数です。数でなければ0です。',
        digit: '十進表記の左から j 番目の数字です。0始まりで、範囲外は−1です。',
        setReplies: '相手が返せると見積もった割合を候補に記録します。',
        replies: '候補に記録した割合を読みます。',
        submit:
          'choose 専用です。候補にない操作を選ぶときに return submit(\'{"id":"pass"}\') のように書きます。',
      },
    },
    {
      title: 'ブックと手札の照合',
      note: 'generate で startBook → remember → prioritize → addBookCandidates の順に使います。一致した組の番号と、追加後の候補番号は別です。',
      entries: {
        startBook:
          '照合をリセットして手札の枚数を返します。true なら公開された次の札を含む予測専用です。次が見えなければ0を返します。',
        remember:
          '空白区切りの定型を登録します。例は remember("57 QK 4=2^2", true) です。true でXの代用を許し、新たな一致件数を返します。1回にUTF-16で2048単位までです。',
        loadBook:
          'basic（基本の役と式）、prime（素数）、composite（特殊役と式）、products（積）から指定レベルまでの未読分を照合し、新たな一致件数を返します。',
        matches: '一致した組の総数です。最大5000件です。',
        bookBound:
          '以降に登録する組を指定値より大きいものに絞ります。true なら小さいものに絞ります。残り札の照合には全件使います。',
        substitute: '不足する絵札などの置き換えを指定します。例は substitute("K=A3", 5) です。',
        repeatPattern: 'cover の繰り返しに使う組を指定します。',
        shortlist:
          '指定枚数に絞り、上限まで残して組に番号を振り直します。枚数が0なら複数の枚数から選びます。',
        matchWidth: '組の主な札の枚数です。',
        matchUsed: '組に使う札の合計枚数です。',
        matchValue: '組の主な札の値です。表記は candidateValue と同じです。',
        matchEquation: '式を使う組か調べます。',
        matchCount: '組に含まれる指定ランクの枚数です。',
        matchTotal: '指定したランクの集合に含まれる札の合計枚数です。',
        matchMask: '使うランクのビット集合です。ランク r は 1 << r に対応します。',
        leftoverMask: '組を出した後に残るランクのビット集合です。',
        matchCardId: '主な札の左から pos 番目の札IDです。予測中は使えません。',
        cover:
          '指定した組を使った後、残りを出し切れるなら1、残るなら0、重複などで使えなければ−1です。cover(-1) で手札全体を調べます。',
        prioritize: '一致した組に優先度を付けます。',
        addBookCandidates:
          '採点した組を優先度順に候補へ加え、追加件数を返します。予測中は使えません。',
      },
    },
    {
      title: '仮配札と試行',
      note: '伏せ札を配り直して候補を試します。depth には続けて進める操作数を0〜3で指定します。',
      entries: {
        sample:
          '候補を試した評価値を返します。誤宣言なら foul、拒否や失敗なら rejected、試行枠がなければ exhausted です。',
        sampleWith:
          '試行後の局面を evaluate で採点します。拒否や試行枠切れのときは採点しません。評価関数からの再呼び出しはできません。',
        afterValue: 'sampleWith の評価関数専用です。試行後の表示を元の席から読みます。',
        afterSize: 'sampleWith の評価関数専用です。試行後の配列の長さを返します。',
        compareTrials:
          '候補を試行で比べ、選んだ候補番号を返します。checkFirst が true なら先に拒否と誤宣言を除きます。',
        formOptions:
          '候補生成と試行で、同ランクの組や階段に限るか、場と同じ枚数を優先するか指定します。',
        sampleCounts:
          '伏せ札を配り直し、各席の指定ランクの枚数を数えます。true なら次の1枚も含めます。',
        sampledCount: '直近の仮配札で指定した席の集計結果を返します。',
        sampledCanMake:
          '直近の仮配札で、その席に式の右辺を含む札が揃うか調べます。Xの代用を許し、式の正誤は判定しません。',
        foul: '誤宣言として受理されました。',
        rejected: '拒否されるか試行に失敗しました。次の候補を試せます。',
        exhausted: '試行枠を使い切りました。ここまでで手を選びます。',
      },
    },
    {
      title: '思考時間',
      entries: {
        remainingMs: '通常の卓で自作botの思考期限までの残りミリ秒を返します。試し対局では0です。',
        saveBest:
          '候補の入力を暫定手として保存し、候補番号を返します。思考期限で中断されたときに使われます。',
        delay: '思考開始から着手までの最短時間を500〜4500ミリ秒の範囲で指定します。',
      },
    },
  ]
  let search = ''
  $: query = search.trim().toLowerCase()
  $: groups = sections
    .map(({ title, note, entries }) => ({
      title,
      note,
      rows: Object.entries(entries).filter(([name, text]) =>
        (title + ' ' + name + ' ' + text).toLowerCase().includes(query),
      ),
    }))
    .filter((group) => group.rows.length)
</script>

<div class="page guide">
  <div class="spread">
    <h1>bot SDK</h1>
    <a href="#/bots">bot編集へ</a>
  </div>
  <section class="stack">
    <h2>最初の1手を選ぶ</h2>
    <p>
      AssemblyScript で <code>./sdk</code> から関数を読み込みます。この例は、表示中の操作から作られた候補を試して1手を選びます。
    </p>
    <pre class="panel"><code>{example.trim()}</code></pre>
    <p>
      <code>choose(level: i32, seed: i32): i32</code> は必須です。候補番号か <code>submit</code> の戻り値を返します。level
      は1〜5の強さ、seed は手を選ぶときの乱数シードです。
    </p>
    <p>
      <code>generate(level: i32, seed: i32): void</code>
      を公開すると、毎手、空の候補一覧から自分で候補を作れます。続けて同じWasmで <code>choose</code> が呼ばれます。
    </p>
    <p>
      ソースはJSONで96KiB、ビルドしたWasmはBase64で128KiB、実行メモリは1MiBまでです。試し対局では1手の試行枠が
      <code>18 + 9 × level</code> 操作です。
    </p>
  </section>
  <section class="stack">
    <h2>関数と定数</h2>
    <input
      type="search"
      aria-label="関数と定数を検索"
      placeholder="関数名や説明で検索"
      bind:value={search}
    />
    {#each groups as group}
      <section class="stack">
        <h3>{group.title}</h3>
        {#if group.note}<p>{group.note}</p>{/if}
        <dl>
          {#each group.rows as [name, description]}
            <dt><code>{signatures.get(name) ?? name}</code></dt>
            <dd>{description}</dd>
          {/each}
        </dl>
      </section>
    {:else}
      <p role="status">該当する項目がありません。検索語を変えてください。</p>
    {/each}
  </section>
  <details>
    <summary>SDKのソースを読む</summary>
    <pre class="panel"><code>{sdk}</code></pre>
  </details>
</div>

<style>
  .guide {
    max-width: 800px;
    margin-inline: auto;
  }
  section {
    gap: 12px;
  }
  section section {
    margin-top: 12px;
  }
  dt {
    font-weight: 700;
    color: var(--accent);
  }
  dd {
    margin-top: 4px;
  }
  dd + dt {
    margin-top: 16px;
  }
  code {
    font-size: var(--sm);
    letter-spacing: 0;
    overflow-wrap: anywhere;
  }
  pre {
    white-space: pre-wrap;
    line-height: 1.7;
  }
  details pre {
    margin-top: 12px;
  }
</style>
