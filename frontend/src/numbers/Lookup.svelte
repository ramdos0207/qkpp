<script lang="ts">
  import { onDestroy } from 'svelte'
  import GoalAdd from '../stats/GoalAdd.svelte'
  import Expression from '../play/Expression.svelte'
  import { shortToken } from '../stats/goals'
  import HandResults from './HandResults.svelte'
  import PracticeAdd from './PracticeAdd.svelte'
  import Card from '../Card.svelte'
  import { cached, dateText, numberInfo, remember, sound, me, route } from '../app'
  import Keypad from './Keypad.svelte'
  import {
    compute,
    type NumberResult,
    type Permutation,
    type Wildcards,
    type Verification,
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
  const handExamples = ['A23456789QK', '62K3', 'TQXJ']
  let input = ''
  let count = 2
  let recordKey = ''
  let history: Record[] = []
  let clear = false
  let server = false
  let details = !cached('math.simple', false)
  let realtime = cached('math.realtime', true)
  let judgment: { prime: boolean; number: string; probable?: boolean } | undefined
  let maximum: Promise<Permutation> | undefined
  let answer: NumberResult | undefined
  let wildcard: Wildcards | undefined
  let check: Verification | undefined
  let hand: Hand | undefined
  let resultCount = 2
  let expanded = 32
  let busy: 'preview' | 'submit' | undefined
  let previewTimer: number | undefined
  let error = ''
  let current = ''
  let resultArea: HTMLElement
  let responseId = 0
  $: if (recordKey !== 'search.' + ($me.id || 'guest')) {
    recordKey = 'search.' + ($me.id || 'guest')
    history = cached(recordKey, [])
  }
  $: isHand = $route[1] === 'hand'
  $: inputMode = modeFor(normalize(input), isHand)
  $: minimal = !details && !isHand
  $: recent = history.filter((item) => (item.mode === 'hand') === isHand)
  $: if ($route[0] === 'math') {
    const query = ($route[2] ?? '').slice(0, 128)
    if (isHand) setInput(query, query.length === 1 ? 1 : 2)
    else if ($route[1] === 'lookup' || $route[1] === 'check') setInput(query)
    else if (!$route[1]) setInput('')
  }
  $: if (!isHand) schedulePreview(normalize(input), realtime)
  onDestroy(resetResult)

  function modeFor(value: string, hand: boolean): Mode {
    return hand ? 'hand' : value.includes('=') ? 'check' : 'number'
  }
  function resetResult() {
    clearTimeout(previewTimer)
    ++responseId
    busy = undefined
    judgment = maximum = answer = wildcard = check = hand = undefined
    error = ''
    current = ''
  }
  function setInput(sample: string, size = 2) {
    input = sample
    count = size
    if (sample) void submit()
    else resetResult()
  }
  function schedulePreview(value: string, enabled: boolean) {
    // Links and history entries already submit their input synchronously.
    if (value && value === current && (enabled || busy !== 'preview')) return
    resetResult()
    if (enabled && value && !/[=*^]$/.test(value)) {
      previewTimer = window.setTimeout(() => void submit(true), 150)
    }
  }
  function display(show: boolean) {
    details = show
    remember('math.simple', !show)
    if (current && current === normalize(input)) void submit(true)
  }
  async function submit(preview = false) {
    resetResult()
    const request = responseId
    current = normalize(input)
    const mode = modeFor(current, isHand)
    expanded = 32
    resultCount = count
    if (!current) {
      error = isHand ? '手札を入力してください。' : '数または式を入力してください。'
      return
    }
    const only = !details && !isHand
    if (only && current.includes('X')) {
      error = '「詳細を表示」をオンにするか、Xを宣言した値に置き換えてください。'
      return
    }
    busy = preview ? 'preview' : 'submit'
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
        if (!preview) reveal()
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
        if (!preview && !only) mark(data.number)
      } else {
        answer = data
        maximum = compute<Permutation>({ op: 'permutation', input: current }, server)
        label = verdict(data.number, data.prime)
        if (!preview) mark(data.number, 'lookup', data.prime ? [] : (data.factors ?? []))
      }
      if (preview) return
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
      reveal()
    } catch (e) {
      if (request === responseId)
        error =
          e instanceof Error && /[ぁ-龠]/.test(e.message)
            ? e.message
            : '計算できません。通信を確認するか端末での判定に切り替えてください。'
    } finally {
      if (request === responseId) busy = undefined
    }
  }
  function reveal() {
    sound('tap')
    const request = responseId
    requestAnimationFrame(() => {
      if (request !== responseId) return
      const rect = resultArea?.getBoundingClientRect()
      if (rect && (rect.top > innerHeight - 240 || rect.bottom < 0 || rect.top < -64))
        resultArea.scrollIntoView({ block: 'start' })
    })
  }
  function openNumber(n: string) {
    if (isHand) location.hash = '/math/lookup/' + n
    else setInput(n)
  }
</script>

<div class="columns">
  <div class="stack">
    <form class="stack panel" on:submit|preventDefault={() => submit()}>
      {#if !isHand}
        <div class="row options">
          <label class="check">
            <input
              type="checkbox"
              checked={details}
              on:change={(e) => display(e.currentTarget.checked)}
            />
            詳細を表示
          </label>
          <label class="check">
            <input
              type="checkbox"
              bind:checked={realtime}
              on:change={(e) => remember('math.realtime', e.currentTarget.checked)}
            />
            リアルタイムモード
          </label>
        </div>
      {/if}
      <Keypad
        bind:value={input}
        handOnly={isHand}
        title={isHand ? '手札' : '数または式'}
        placeholder={isHand ? '例　' + handExamples[0] : ''}
      />
      {#if isHand}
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
        <button class="primary" disabled={busy === 'submit'}>
          {busy === 'submit'
            ? '計算中…'
            : inputMode === 'number'
              ? '判定する'
              : inputMode === 'hand'
                ? '探す'
                : '検算する'}
        </button>
      </div>
      {#if error}<p role="alert" class="error">{error}</p>{/if}
      <small class="muted">
        {#if inputMode === 'number'}A・T・J・Q・K は 1・10・11・12・13。{minimal
            ? 'X は宣言した値を入力します。'
            : 'X は3枚まで指定できます。'}
        {:else if inputMode === 'check'}積は × または *、指数は ^ で入力します。256=2^2^3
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
      <HandResults {hand} {current} count={resultCount} {openNumber} search={setInput} />
    {:else if isHand && !busy}
      <div class="stack examples">
        <h2>入力例</h2>
        {#each handExamples as sample}
          <button class="sample" on:click={() => setInput(sample)}>
            <span class="recipe">
              {#each sample as rank}<Card card={rank} size={32} />{/each}
            </span>
            <span class="muted">2枚出し</span>
          </button>
        {/each}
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
                <button class="link number" on:click={() => setInput(item.input, item.count)}>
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
    grid-template-columns: minmax(16rem, 0.88fr) minmax(0, 1.12fr);
    gap: 32px;
    align-items: start;
  }
  .output {
    scroll-margin-top: 24px;
  }
  .options {
    font-size: var(--sm);
    column-gap: 16px;
  }
  .permutation {
    gap: 8px;
  }
  .permutation button {
    font-size: var(--lg);
    white-space: normal;
  }
  .submit {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 8.5rem), 1fr));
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
