<script lang="ts">
  import GoalAdd from '../stats/GoalAdd.svelte'
  import Expression from '../play/Expression.svelte'
  import { shortToken } from '../stats/goals'
  import { practiceToken } from './practice'
  import HandResults from './HandResults.svelte'
  import PracticeAdd from './PracticeAdd.svelte'
  import Card from '../Card.svelte'
  import { cached, dateText, numberInfo, remember, sound, me, toast, route } from '../app'
  import Keypad from './Keypad.svelte'
  import {
    compute,
    type NumberResult,
    type Permutation,
    type Wildcards,
    type Verification,
    type Info,
  } from './compute'
  import { digits, normalize, formula, verdict } from './notation'
  import { mark } from './api'

  type Mode = 'number' | 'check' | 'hand'
  type Hand = {
    moves: { number: string; text: string; values: number[]; special: boolean; prime: boolean }[]
    partial: boolean
    joker: boolean
  }
  type Record = { mode: Mode; input: string; count: number; time: number; label: string }
  const choices = {
    number: { label: '数字または札', samples: ['QK', 'A729', '6X7', 'A779K'] },
    check: {
      label: '数と素因数分解の式',
      samples: ['6=2*3', 'Q=3*4', '32768=2^15'],
    },
    hand: { label: '手札', samples: ['A23456789QK', '62K3', 'TQXJ'] },
  }
  let mode: Mode = 'number'
  let input = ''
  let count = 2
  let recordKey = ''
  let history: Record[] = []
  let clear = false
  let server = false
  let simple = cached('math.simple', false)
  let judgment: { prime: boolean; number: string; probable?: boolean } | undefined
  let maximum: Promise<Permutation> | undefined
  let answer: NumberResult | undefined
  let wildcard: Wildcards | undefined
  let check: Verification | undefined
  let hand: Hand | undefined
  let resultCount = 2
  let expanded = 32
  let page = 0
  let busy = false
  let error = ''
  let current = ''
  let resultArea: HTMLElement
  let responseId = 0
  $: if (recordKey !== 'search.' + ($me.id || 'guest')) {
    recordKey = 'search.' + ($me.id || 'guest')
    history = cached(recordKey, [])
  }
  $: minimal = simple && mode !== 'hand'
  $: recent = history.filter((item) => (item.mode === 'hand') === (mode === 'hand'))
  $: if ($route[0] === 'math') {
    const query = ($route[2] ?? '').slice(0, 128)
    if ($route[1] === 'hand') switchTo('hand', query, query.length === 1 ? 1 : 2)
    else if ($route[1] === 'check') switchTo('check', query)
    else if ($route[1] === 'lookup') switchTo(query.includes('=') ? 'check' : 'number', query)
    else if (!$route[1]) switchTo('number')
  }
  function resetResult() {
    ++responseId
    busy = false
    judgment = maximum = answer = wildcard = check = hand = undefined
    error = ''
    current = ''
  }
  function switchTo(next: Mode, sample = '', size = 2) {
    resetResult()
    mode = next
    input = sample
    count = size
    if (sample) void submit()
  }
  function display(only: boolean) {
    simple = only
    remember('math.simple', only)
    if (current && current === normalize(input)) void submit()
    else resetResult()
  }
  function recall(item: Record) {
    switchTo(item.mode, item.input, item.count)
  }
  async function submit() {
    resetResult()
    const request = responseId
    current = normalize(input)
    if (mode === 'number' && current.includes('=')) mode = 'check'
    page = 0
    expanded = 32
    resultCount = count
    if (!current) {
      error = choices[mode].label + 'が空です。入力してください。'
      return
    }
    const only = simple && mode !== 'hand'
    if (only && current.includes('X')) {
      error = '大会用では候補を表示しません。Xを宣言した値に置き換えてください。'
      return
    }
    busy = true
    try {
      if (only && mode === 'number') {
        const number = digits(current)
        // Above 24 digits the shared library also reports whether the result is probabilistic.
        const result = await compute<{ prime: boolean; probable?: boolean }>(
          { op: number.length > 24 ? 'info' : 'prime', input: current },
          server,
        )
        if (request !== responseId) return
        judgment = { number, prime: result.prime, probable: result.probable }
        sound('tap')
        reveal()
        return
      }
      const data = await compute<NumberResult | Wildcards | Verification | Hand>(
        { op: mode, input: current, count },
        server,
      )
      if (request !== responseId) return
      let label = ''
      if ('matches' in data) {
        wildcard = data
        label = data.matches.length + '通り'
      } else if ('moves' in data) {
        hand = data
        label = data.moves.length + (data.partial ? '以上' : '') + '件'
      } else if ('valid' in data) {
        check = data
        label = data.valid ? '正しい式' : '誤った式'
        if (!only) mark(data.number)
      } else {
        answer = data
        maximum = compute<Permutation>({ op: 'permutation', input: current }, server)
        label = verdict(data.number, data.prime)
        mark(data.number, 'lookup', data.prime ? [] : (data.factors ?? []))
      }
      if (!only) {
        history = [
          { mode, input: current, label, count: resultCount, time: Date.now() },
          ...history.filter(
            (r) =>
              r.input !== current ||
              r.mode !== mode ||
              (mode === 'hand' && r.count !== resultCount),
          ),
        ].slice(0, 100)
        remember(recordKey, history)
      }
      sound('tap')
      reveal()
    } catch (e) {
      if (request === responseId)
        error =
          e instanceof Error && /[ぁ-龠]/.test(e.message)
            ? e.message
            : '計算できません。通信を確認するか端末での判定に切り替えてください。'
    } finally {
      if (request === responseId) busy = false
    }
  }
  function reveal() {
    requestAnimationFrame(() => {
      const rect = resultArea?.getBoundingClientRect()
      if (rect && (rect.top > innerHeight - 240 || rect.bottom < 0 || rect.top < -64))
        resultArea.scrollIntoView({ block: 'start' })
    })
  }
  async function loadPage(next: number) {
    if (!answer) return
    const id = responseId
    try {
      const data = await compute<Info>(
        { op: 'info', input: answer.number, offset: next * 64 },
        server,
      )
      if (responseId !== id) return
      answer.recipes = data.recipes
      page = next
    } catch {
      toast('作り方を取得できません。再試行してください。', true)
    }
  }
  function openNumber(n: string) {
    if (mode === 'hand') location.hash = '/math/lookup/' + n
    else switchTo('number', n)
  }
</script>

<div class="columns">
  <div class="stack">
    <form class="stack panel" on:submit|preventDefault={submit}>
      {#if mode !== 'hand'}
        <div class="options">
          <label class="field">
            調べ方
            <select value={mode} on:change={(e) => switchTo(e.currentTarget.value as Mode)}>
              <option value="number">素数判定</option>
              <option value="check">合成数出しの検算</option>
            </select>
          </label>
          <label class="field">
            表示する情報
            <select
              value={simple ? 'simple' : 'full'}
              on:change={(e) => display(e.currentTarget.value === 'simple')}
            >
              <option value="full">詳細も表示</option>
              <option value="simple">結果だけ（大会用）</option>
            </select>
          </label>
        </div>
      {/if}
      <Keypad
        bind:value={input}
        {mode}
        title={choices[mode].label}
        placeholder={'例　' + formula(choices[mode].samples[0])}
      />
      {#if mode === 'hand'}
        <label class="field">
          場に出す枚数
          <select bind:value={count}>
            {#each Array(11) as _, i}<option value={i + 1}>{i + 1}枚</option>{/each}
          </select>
        </label>
      {/if}
      <div class="submit">
        <select aria-label="計算する場所" bind:value={server}>
          <option value={false}>端末で計算</option>
          <option value={true}>サーバーで計算</option>
        </select>
        <button class="primary" disabled={busy}>
          {busy
            ? '計算中…'
            : mode === 'number'
              ? '判定する'
              : mode === 'hand'
                ? '探す'
                : '検算する'}
        </button>
      </div>
      {#if error}<p role="alert" class="error">{error}</p>{/if}
      <small class="muted">
        {#if mode === 'number'}A・T・J・Q・K は 1・10・11・12・13。{minimal
            ? 'X は宣言した値を入力します。'
            : 'X は3枚まで指定できます。'}
        {:else if mode === 'check'}積は × または *、指数は ^ で入力します。256=2^2^3
          のように指数を重ねると右から計算します。
        {:else}A〜K・X を1文字ずつ入力します。絵札は T・J・Q・K を使ってください。{/if}
      </small>
    </form>
  </div>
  <div class="stack output" bind:this={resultArea} aria-live="polite">
    {#if judgment}
      <div class="stack summary" class:prime={judgment.prime}>
        <h2 class:accent={judgment.prime}>
          {verdict(judgment.number, judgment.prime)}{judgment.probable ? '（確率的判定）' : ''}
        </h2>
        <p class="large number">{judgment.number}</p>
      </div>
    {:else if answer}
      <div class="stack summary" class:prime={answer.prime}>
        <div class="spread">
          <h2 class:accent={answer.prime}>{verdict(answer.number, answer.prime)}</h2>
          {#if answer.index}<strong class="muted num">No.{answer.index}</strong>{/if}
        </div>
        <p class="large number">{answer.number}</p>
        {#if answer.probable}<small>
            確率的判定です。32個の底を使った検査を通過しました。
          </small>{/if}
        {#if !answer.prime && answer.number !== '0' && answer.number !== '1'}
          {#if answer.factors}
            <div class="row number factorization">
              {#each [...new Set(answer.factors)] as p, i}
                {@const exponent = answer.factors.filter((x) => x === p).length}
                {#if i > 0}×{:else}={/if}
                <button class="link" on:click={() => openNumber(p)}>
                  {p}{exponent > 1 ? formula('^' + exponent) : ''}
                </button>
              {/each}
            </div>
          {:else}
            <small>分解の計算上限に達しました。判定結果のみ表示しています。</small>
          {/if}
        {/if}
        {#if answer.tags.length}
          <div class="row">
            {#each answer.tags as tag}<span class="tag">{tag}</span>{/each}
          </div>
        {/if}
        <div class="spread">
          <div class="neighbors">
            {#if answer.previous}<button
                class="link number"
                on:click={() => answer?.previous && openNumber(answer.previous)}
              >
                前の素数　{answer.previous}
              </button>{/if}
            {#if answer.next}<button
                class="link number"
                on:click={() => answer?.next && openNumber(answer.next)}
              >
                次の素数　{answer.next}
              </button>{/if}
          </div>
          {#if answer.number !== '0' && answer.number !== '1'}
            <button on:click={() => answer && numberInfo(answer.number)}>図鑑で見る</button>
            <PracticeAdd input={current} />
          {/if}
        </div>
      </div>
      {#if maximum}
        <section class="stack permutation">
          <h3>並び替え最大素数</h3>
          {#await maximum}
            <small>大きい数から調べています…</small>
          {:then result}
            {#if result.number}
              <div class="row">
                {#if result.number === answer?.number}
                  <strong class="number">{result.number}（入力した数）</strong>
                {:else}
                  <button class="link number" on:click={() => openNumber(result.cards)}>
                    {result.number}
                  </button>
                  {#if result.cards !== result.number}<span class="number muted">
                      {result.cards}
                    </span>{/if}
                {/if}
              </div>
              {#if result.probable}<small>確率的判定です。</small>{/if}
            {:else if result.partial}
              <small class="warning">探索の上限に達しました。最大素数は未確定です。</small>
            {:else}
              <p>すべて使って作れる素数はありません。</p>
            {/if}
          {:catch}
            <small class="error">並び替えを調べられませんでした。もう一度判定してください。</small>
          {/await}
          <small class="muted">入力した1文字を1枚として並べ替えます。絵札は分けません。</small>
        </section>
      {/if}
      <div class="stack">
        <h3>札での作り方 <span class="muted">{answer.total}通り</span></h3>
        {#if answer.total}
          <div class="recipes">
            {#each answer.recipes as recipe}
              <div class="recipe" aria-label={recipe}>
                {#each recipe as rank}<Card card={rank} size={36} />{/each}
              </div>
            {/each}
          </div>
          <GoalAdd
            name="札での作り方"
            tokens={answer.recipes.map(practiceToken).filter(Boolean)}
            choices
          />
          {#if answer.total > 64}
            <div class="row">
              <button disabled={page === 0} on:click={() => loadPage(page - 1)}>前へ</button>
              <span>{page + 1} / {Math.ceil(answer.total / 64)}</span>
              <button
                disabled={(page + 1) * 64 >= answer.total}
                on:click={() => loadPage(page + 1)}
              >
                次へ
              </button>
            </div>
          {/if}
        {:else}<p class="muted">ジョーカーを使わずに作る方法はありません。</p>{/if}
      </div>
    {:else if wildcard}
      <h2>素数になる宣言 <span class="muted">{wildcard.matches.length}通り</span></h2>
      <p class="number">{current}</p>
      {#if wildcard.matches.length}
        <GoalAdd
          name="Xを含む素数"
          tokens={[
            ...new Set(
              wildcard.matches
                .slice(0, Math.min(expanded, 200))
                .map((m) => shortToken(m.number))
                .filter(Boolean),
            ),
          ]}
        />
        <table>
          <thead><tr><th>X の値（左から）</th><th>素数</th></tr></thead><tbody>
            {#each wildcard.matches.slice(0, expanded) as match}
              <tr>
                <td class="number">{match.values.join('、')}</td><td>
                  <button class="link number" on:click={() => openNumber(match.number)}>
                    {match.number}
                  </button>
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
        {#if expanded < wildcard.matches.length}<button on:click={() => (expanded += 32)}>
            続きを表示
          </button>{/if}
      {:else}<p>組み合わせを変えて試してください。</p>{/if}
    {:else if check}
      <div class="stack summary" class:prime={check.valid}>
        <h2 class:error={!check.valid} class:accent={check.valid}>
          {check.valid ? '正しい合成数出しです' : '式が正しくありません'}
        </h2>
        <strong class="number expression"><Expression text={digits(current)} /></strong>
        {#if !minimal}
          <p class="number">右辺の積　{check.product}</p>
          {#if check.invalid.length}<p class="error">
              {check.invalid.join('、')} は素数ではありません。素因数に分けてください。
            </p>{/if}
          {#if check.product !== check.number}<p class="error">
              左右の値が異なります。掛け算を確認してください。
            </p>
          {:else if !check.valid && !check.invalid.length}<p class="error">
              左辺が素数です。合成数を入力してください。
            </p>{/if}
          <div>
            <button on:click={() => check && openNumber(check.number)}>左辺を調べる</button>
          </div>
        {/if}
      </div>
    {:else if hand}
      <HandResults
        {hand}
        {current}
        count={resultCount}
        {openNumber}
        search={(cards, n) => switchTo('hand', cards, n)}
      />
    {:else if !busy && !minimal}
      <div class="stack examples">
        <h2>入力例</h2>
        {#each choices[mode].samples as sample}
          <button class="sample" on:click={() => switchTo(mode, sample)}>
            <span class="recipe">
              {#if mode === 'check'}
                <span class="number">{formula(sample)}</span>
              {:else}
                {#each sample as rank}<Card card={rank} size={32} />{/each}
              {/if}
            </span>
            <span class="muted">
              {mode === 'hand'
                ? '2枚出し'
                : mode === 'check'
                  ? '検算する'
                  : sample.includes('X')
                    ? 'X の候補'
                    : digits(sample)}
            </span>
          </button>
        {/each}
        {#if mode === 'number'}
          <button class="sample" on:click={() => switchTo('check', 'Q=2^2*3')}>
            <span class="number">{formula('Q=2^2*3')}</span>
            <span class="muted">合成数出しの検算</span>
          </button>
        {/if}
      </div>
    {/if}
  </div>
</div>
{#if !minimal && recent.length}
  <details>
    <summary>この端末の履歴（{recent.length}件）</summary>
    <div class="stack">
      <table>
        <tbody>
          {#each recent as item}
            <tr>
              <td>
                <button class="link number" on:click={() => recall(item)}>
                  {formula(item.input)}
                </button>
              </td>
              <td>
                <small>{item.mode === 'hand' ? item.count + '枚 ・ ' : ''}{item.label}</small>
              </td>
              <td class="muted"><small>{dateText(item.time, true)}</small></td>
            </tr>
          {/each}
        </tbody>
      </table>
      <div class="row">
        {#if clear}
          <span>履歴を削除しますか？</span>
          <button
            class="danger"
            on:click={() => {
              history = history.filter((item) => !recent.includes(item))
              remember(recordKey, history)
              clear = false
            }}
          >
            削除
          </button>
          <button on:click={() => (clear = false)}>戻る</button>
        {:else}<button on:click={() => (clear = true)}>履歴を消す</button>{/if}
      </div>
    </div>
  </details>
{/if}

<style>
  .columns {
    display: grid;
    grid-template-columns: minmax(0, 0.88fr) minmax(0, 1.12fr);
    gap: 32px;
    align-items: start;
  }
  .output {
    scroll-margin-top: 24px;
  }
  .permutation {
    gap: 8px;
  }
  .permutation button {
    font-size: var(--lg);
    white-space: normal;
  }
  .options {
    display: grid;
    gap: 8px;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 9rem), 1fr));
  }
  .options select {
    font-size: var(--sm);
    min-width: 0;
    padding-inline: 8px;
    width: 100%;
  }
  .submit {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: 8px;
  }
  .submit select {
    font-size: var(--sm);
    padding: 8px 4px;
  }
  .submit button {
    font-size: var(--md);
  }
  .large {
    font-size: var(--xxl);
    line-height: 1.4;
    font-weight: 700;
  }
  .summary {
    padding: 24px;
    background: var(--surface);
    border-radius: var(--large-radius);
  }
  .prime {
    background: var(--subtle);
  }
  .expression :global(.num) {
    white-space: normal;
  }
  .expression,
  .factorization,
  .factorization button {
    font-size: var(--lg);
  }
  .recipe {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    align-items: center;
  }
  .recipes {
    display: flex;
    flex-wrap: wrap;
    gap: 16px 24px;
  }
  .neighbors {
    display: grid;
    gap: 8px;
    justify-items: start;
  }
  .sample {
    display: flex;
    width: 100%;
    text-align: left;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 8px;
    padding: 8px 12px;
  }
  .sample .muted {
    flex: none;
  }
  @media (max-width: 767px) {
    .columns {
      grid-template-columns: minmax(0, 1fr);
      gap: 16px;
    }
    .summary {
      padding: 16px;
    }
    .examples {
      gap: 8px;
    }
  }
</style>
