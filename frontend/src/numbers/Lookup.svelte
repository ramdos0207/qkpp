<script lang="ts">
  import { onDestroy } from 'svelte'
  import DrillRange from './DrillRange.svelte'
  import Expression from '../play/Expression.svelte'
  import { shortToken } from './drill-range'
  import HandResults from './HandResults.svelte'
  import { cached, dateText, remember, sound, me, route } from '../app'
  import Keypad from './Keypad.svelte'
  import {
    Calculator,
    type Info,
    type Permutation,
    type Wildcards,
    type Verification,
  } from './compute'
  import { digits, normalize, formula, verdict } from './notation'
  import { mark } from './api'
  import type { SetOfPlays as Hand } from '../plans/cover'

  type Mode = 'number' | 'check' | 'hand'
  type Record = { mode: Mode; input: string; count: number; time: number; label: string }
  let input = ''
  let manualLimit: number | undefined
  let recordKey = ''
  let history: Record[] = []
  let clear = false
  let details = !cached('math.simple', false)
  let realtime = cached('math.realtime', true)
  let judgment: { prime: boolean; number: string; probable?: boolean } | undefined
  const calculator = new Calculator()
  const search = new Calculator()
  let answer: Info | undefined
  let factors: { number: string; values: string[] | null } | undefined
  let permutations: (Permutation & { input: string }) | undefined
  let permutationError = false
  let searching = false
  let shown = ''
  let wildcard: Wildcards | undefined
  let check: Verification | undefined
  let hand: Hand | undefined
  let resultCount = 0
  let expanded = 32
  let busy: 'preview' | 'submit' | undefined
  let previewTimer: number | undefined
  let slowTimer: number | undefined
  let slow = false
  let error = ''
  let current = ''
  let resultArea: HTMLElement
  let responseId = 0
  $: if (recordKey !== 'search.' + ($me.id || 'guest')) {
    recordKey = 'search.' + ($me.id || 'guest')
    history = cached(recordKey, [])
  }
  $: isHand = $route[1] === 'hand'
  $: if ($route[0] === 'math') {
    const query = ($route[2] ?? '').slice(0, 128)
    if (isHand) setInput(query)
    else if ($route[1] === 'lookup' || $route[1] === 'check') setInput(query)
    else setInput('')
  }
  $: cardCount = Math.min(32, normalize(input).length)
  $: if (manualLimit !== undefined && manualLimit >= cardCount) manualLimit = undefined
  $: count = manualLimit ?? cardCount
  $: if (isHand && current && (current !== normalize(input) || count !== resultCount)) resetResult()
  $: inputMode = modeFor(normalize(input), isHand)
  $: minimal = !details && !isHand
  $: recent = history.filter((item) => (item.mode === 'hand') === isHand)
  $: if (!isHand) schedulePreview(normalize(input), realtime)
  onDestroy(() => {
    cancel()
    calculator.close()
    search.close()
  })

  function modeFor(value: string, hand: boolean): Mode {
    return hand ? 'hand' : value.includes('=') ? 'check' : 'number'
  }
  function cancel() {
    ++responseId
    clearTimeout(previewTimer)
    clearTimeout(slowTimer)
    calculator.cancel()
    search.cancel()
    busy = undefined
    slow = searching = false
    error = ''
    current = ''
  }
  function clearOutput() {
    judgment = answer = wildcard = check = hand = undefined
    permutations = factors = undefined
    permutationError = false
    shown = ''
  }
  function resetResult() {
    cancel()
    clearOutput()
  }
  function setInput(sample: string, size?: number) {
    input = sample
    manualLimit = size
    if (sample) void submit()
    else resetResult()
  }
  function schedulePreview(value: string, enabled: boolean) {
    // Links and history entries already submit their input synchronously.
    if (value && value === current && (enabled || busy !== 'preview')) return
    if (!enabled || !value || /[=*^]$/.test(value)) return resetResult()
    // Keep the displayed input and its results together during the debounce.
    cancel()
    previewTimer = window.setTimeout(() => void submit(true), 150)
  }
  function display(show: boolean) {
    details = show
    remember('math.simple', !show)
    clearOutput()
    if (current && current === normalize(input)) void submit(true)
  }
  async function findPermutations(input: string, request: number) {
    if (permutations?.input === input && permutations.total !== null) return
    searching = true
    permutationError = false
    try {
      const result = await search.run<Permutation>({ op: 'permutation', input })
      if (request !== responseId) return
      permutations = { ...result, input }
      if (result.hasMore) {
        // Counting is optional. Keep the ten known values if it times out.
        const count = await search.run<Permutation>({ op: 'permutationCount', input }, 1000)
        if (request === responseId) permutations.total = count.total
      }
    } catch {
      if (request === responseId && permutations?.input !== input) {
        permutations = undefined
        permutationError = true
      }
    } finally {
      if (request === responseId) searching = false
    }
  }
  async function submit(preview = false) {
    cancel()
    if (isHand || hand || !realtime) clearOutput()
    const request = responseId
    current = normalize(input)
    const mode = modeFor(current, isHand)
    resultCount = isHand ? Math.min(manualLimit ?? 32, current.length) : 0
    if (!current) {
      clearOutput()
      error = isHand ? '手札を入力してください。' : '数または式を入力してください。'
      return
    }
    const only = !details && !isHand
    if (only && current.includes('X')) {
      clearOutput()
      error = '「詳細を表示」をオンにするか、Xを宣言した値に置き換えてください。'
      return
    }
    busy = preview ? 'preview' : 'submit'
    slowTimer = window.setTimeout(() => {
      if (busy || searching) slow = true
    }, 250)
    try {
      if (only && mode === 'number') {
        const number = digits(current)
        // Above 24 digits the shared library also reports whether the result is probabilistic.
        const result = await calculator.run<{ prime: boolean; probable?: boolean }>({
          op: number.length > 24 ? 'info' : 'prime',
          input: current,
        })
        if (request !== responseId) return
        clearOutput()
        judgment = { number, prime: result.prime, probable: result.probable }
        if (!preview) reveal()
        return
      }
      const data = await calculator.run<Info | Wildcards | Verification | Hand>({
        op: mode === 'hand' ? 'handRange' : mode === 'number' ? 'info' : 'check',
        input: current,
        count: resultCount,
      })
      if (request !== responseId) return
      if (!('prime' in data)) clearOutput()
      shown = current
      let label = ''
      if ('matches' in data) {
        expanded = 32
        wildcard = data
        label = data.matches.length + '通り'
      } else if ('moves' in data) {
        hand = data
        label = data.moves.length + Number(data.joker) + (data.partial ? '以上' : '') + '件'
      } else if ('valid' in data) {
        check = data
        label = data.valid ? '正しい式' : '誤った式'
        if (!preview && !only) mark(data.number)
      } else {
        judgment = wildcard = check = hand = undefined
        answer = data
        label = verdict(data.number, data.prime)
        void findPermutations(current, request)
        if (data.prime || data.number === '0' || data.number === '1') {
          factors = undefined
        } else if (factors?.number !== data.number) {
          const result = await calculator.run<{ factors: string[] | null }>({
            op: 'factors',
            input: current,
          })
          if (request !== responseId) return
          factors = { number: data.number, values: result.factors }
        }
        if (!preview) mark(data.number, 'lookup', factors?.values ?? [])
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
      if (request === responseId) {
        if (shown !== current) clearOutput()
        else factors = undefined
        error =
          e instanceof Error && /[ぁ-龠]/.test(e.message)
            ? e.message
            : '端末で計算できませんでした。再読み込みしてお試しください。'
      }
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
      <Keypad bind:value={input} handOnly={isHand} title={isHand ? '手札' : '数または式'} />
      {#if isHand}
        <label class="field">
          1手の上限枚数
          <select
            value={count}
            disabled={!cardCount}
            on:change={(e) => (manualLimit = Number(e.currentTarget.value))}
          >
            {#if !cardCount}<option value={0}>手札と同じ</option>{/if}
            {#each Array(cardCount) as _, i}<option value={i + 1}>{i + 1}枚まで</option>{/each}
          </select>
        </label>
        <small class="muted">合成数出しは左辺の札だけを数えます。</small>
      {/if}
      <button class="primary" disabled={busy === 'submit'}>
        {busy === 'submit' && (slow || isHand)
          ? '計算中…'
          : inputMode === 'number'
            ? '判定する'
            : inputMode === 'hand'
              ? '探す'
              : '検算する'}
      </button>
      {#if error}<p role="alert" class="error">{error}</p>{/if}
    </form>
  </div>
  <div class="stack output" bind:this={resultArea} aria-live="polite">
    {#if slow && busy === 'preview' && shown !== current}
      <small role="status">計算中…</small>
    {/if}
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
        {#if answer.probable}<small>確率的判定です。</small>{/if}
        {#if !answer.prime && answer.number !== '0' && answer.number !== '1'}
          {#if slow && busy && shown === current}<small role="status">
              素因数分解を計算中…
            </small>{/if}
          {#if factors?.values}
            {@const values = factors.values}
            <div class="row number factorization">
              {#if factors.number !== answer.number}
                <small class="muted">前の結果　{factors.number}</small>
              {/if}
              {#each [...new Set(values)] as p, i}
                {@const exponent = values.filter((x) => x === p).length}
                {#if i > 0}×{:else}={/if}
                <button class="link" on:click={() => openNumber(p)}>
                  {p}{exponent > 1 ? formula('^' + exponent) : ''}
                </button>
              {/each}
            </div>
          {:else if factors?.number === answer.number}
            <small>分解の計算上限に達しました。判定結果のみ表示しています。</small>
          {/if}
        {/if}
        {#if answer.tags.length}
          <div class="row">
            {#each answer.tags as tag}<span class="tag">{tag}</span>{/each}
          </div>
        {/if}
      </div>
      <section class="stack permutation">
        <div class="spread">
          <h3>並べ替えで作れる素数</h3>
          {#if permutations && permutations.input !== shown}
            <small class="muted">前の入力　<span class="number">{permutations.input}</span></small>
          {/if}
        </div>
        {#if slow && searching}<small role="status">
            {permutations?.input === shown && permutations.hasMore
              ? '通り数を計算中…'
              : '並べ替えを計算中…'}
          </small>{/if}
        {#if permutations}
          {@const result = permutations}
          {@const original = digits(result.input)}
          {#each result.primes as prime}
            <div class="row">
              {#if prime.number === original}
                <strong class="number" aria-current="true">{prime.number}</strong>
              {:else}
                <button class="link number" on:click={() => openNumber(prime.cards)}>
                  {prime.number}
                </button>
              {/if}
              {#if prime.cards !== prime.number}<span class="number muted">
                  {prime.cards}
                </span>{/if}
              {#if prime.probable}<small>確率的判定です。</small>{/if}
            </div>
          {/each}
          {#if result.hasMore}
            <p>
              ほか{#if result.total !== null}{result.total -
                  result.primes.length}通り（全{result.total}通り）{/if}
            </p>
          {:else if result.total}
            <small class="muted">全{result.total}通り</small>
          {/if}
          {#if result.partial}
            <small class="warning">探索の上限に達しました。</small>
          {:else if !result.primes.length}
            {#if result.reason === 'multipleOf2Or5'}
              <p>2または5の倍数です</p>
            {:else if result.reason === 'multipleOf3'}
              <p>3の倍数です</p>
            {:else}
              <p>素数になりません</p>
            {/if}
          {/if}
        {:else if permutationError}
          <small class="error">並べ替えを調べられませんでした。もう一度判定してください。</small>
        {/if}
      </section>
    {:else if wildcard}
      <h2>素数になる宣言 <span class="muted">{wildcard.matches.length}通り</span></h2>
      <p class="number">{shown}</p>
      {#if wildcard.matches.length}
        <DrillRange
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
        <strong class="number expression"><Expression text={digits(shown)} /></strong>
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
    {/if}
  </div>
</div>
{#if !minimal && recent.length}
  <details>
    <summary>履歴</summary>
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
                <small>{item.mode === 'hand' ? item.count + '枚まで ・ ' : ''}{item.label}</small>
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
  .permutation button,
  .permutation strong {
    font-size: var(--lg);
    white-space: normal;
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
  @media (max-width: 767px) {
    .columns {
      grid-template-columns: minmax(0, 1fr);
      gap: 16px;
    }
    .summary {
      padding: 16px;
    }
  }
</style>
