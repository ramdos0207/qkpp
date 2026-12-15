<script lang="ts">
  import PracticeAdd from './PracticeAdd.svelte'
  import Card from '../Card.svelte'
  import { cached, dateText, numberInfo, remember, sound, me, toast, route } from '../app'
  import Keypad from './Keypad.svelte'
  import {
    compute,
    type NumberResult,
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
    number: { title: '素数判定', label: '数字または札', samples: ['QK', 'A729', '6X7', 'QT7'] },
    check: {
      title: '合成数出しの検算',
      label: '数と素因数分解の式',
      samples: ['6=2*3', 'Q=3*4', '32768=2^15'],
    },
    hand: { title: '手札から探す', label: '手札', samples: ['A23456789QK', '62K3', 'TQXJ'] },
  }
  let mode: Mode = 'number'
  let input = ''
  let count = 2
  let recordKey = ''
  let history: Record[] = []
  let clear = false
  let server = false
  let answer: NumberResult | undefined
  let wildcard: Wildcards | undefined
  let check: Verification | undefined
  let hand: Hand | undefined
  let filter = 'all'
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
  $: if ($route[1] === 'lookup' && $route[2]) {
    const query = $route[2].slice(0, 128)
    switchTo(query.includes('=') ? 'check' : 'number', query)
  }
  $: shown =
    hand?.moves.filter(
      (move) => filter === 'all' || (filter === 'prime' ? move.prime : !move.prime),
    ) ?? []

  function switchTo(next: Mode, sample = '', size = 2) {
    ++responseId
    mode = next
    input = sample
    count = size
    busy = false
    answer = wildcard = check = hand = undefined
    error = ''
    if (sample) void submit()
  }
  function recall(item: Record) {
    switchTo(item.mode, item.input, item.count)
  }
  async function submit() {
    const request = ++responseId
    current = normalize(input)
    error = ''
    page = 0
    expanded = 32
    filter = 'all'
    answer = wildcard = check = hand = undefined
    if (!current) {
      error = choices[mode].label + 'が空です。入力してください。'
      return
    }
    busy = true
    try {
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
        mark(data.number)
      } else {
        answer = data
        label = verdict(data.number, data.prime)
        mark(data.number, 'lookup', data.prime ? [] : (data.factors ?? []))
      }
      history = [
        { mode, input: current, label, count, time: Date.now() },
        ...history.filter(
          (r) => r.input !== current || r.mode !== mode || (mode === 'hand' && r.count !== count),
        ),
      ].slice(0, 100)
      remember(recordKey, history)
      sound('tap')
      requestAnimationFrame(() => {
        const rect = resultArea?.getBoundingClientRect()
        if (rect && (rect.top > innerHeight - 240 || rect.bottom < 0 || rect.top < -64))
          resultArea.scrollIntoView({ block: 'start' })
      })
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
    switchTo('number', n)
  }
</script>

<div class="columns">
  <div class="stack">
    <form class="stack panel" on:submit|preventDefault={submit}>
      <label class="field">
        調べ方
        <select value={mode} on:change={(e) => switchTo(e.currentTarget.value as Mode)}>
          {#each Object.entries(choices) as [key, value]}<option value={key}>
              {value.title}
            </option>{/each}
        </select>
      </label>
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
        {#if mode === 'number'}A・T・J・Q・K は 1・10・11・12・13。X は3枚まで指定できます。
        {:else if mode === 'check'}積は × または *、指数は ^ で入力します。
        {:else}A〜K・X を1文字ずつ入力します。絵札は T・J・Q・K を使ってください。{/if}
      </small>
    </form>
  </div>
  <div class="stack output" bind:this={resultArea} aria-live="polite">
    {#if answer}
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
        <strong class="number expression">{formula(digits(current))}</strong>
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
        <div><button on:click={() => check && openNumber(check.number)}>左辺を調べる</button></div>
      </div>
    {:else if hand}
      <h2>出せる数 <span class="muted">{shown.length}件</span></h2>
      <p class="number">調べた手札　{current}</p>
      <nav class="tabs" aria-label="出せる数の種類">
        {#each [['all', 'すべて'], ['prime', '素数'], ['other', '合成数・特殊役']] as [key, title]}
          <button
            class:active={filter === key}
            on:click={() => {
              filter = key
              expanded = 32
            }}
          >
            {title}
          </button>
        {/each}
      </nav>
      {#if hand.partial}<p class="warning">
          探索の上限に達しました。大きい札から見つかった候補を表示しています。
        </p>{/if}
      {#if hand.joker}<p>ジョーカー1枚でも出せます。出すとすぐに場が流れます。</p>{/if}
      {#if shown.length}
        <small class="muted">数ごとに1通りの例を表示します。</small>
        <table>
          <thead><tr><th>数</th><th>出し方</th></tr></thead><tbody>
            {#each shown.slice(0, expanded) as move}
              <tr>
                <td>
                  <button class="link number" on:click={() => openNumber(move.number)}>
                    {move.number}
                  </button>
                </td>
                <td class="number">
                  {formula(move.text)}
                  {#if move.special}<span class="tag">特殊役</span>{/if}
                  {#if move.values.length}<small>（X = {move.values.join('、')}）</small>{/if}
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
        {#if expanded < shown.length}<button on:click={() => (expanded += 32)}>
            続きを表示
          </button>{/if}
      {:else}<p>候補が見つかりません。枚数や手札を変えてください。</p>{/if}
    {:else if !busy}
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
      </div>
    {/if}
  </div>
</div>
{#if history.length}
  <details>
    <summary>この端末の履歴（{history.length}件）</summary>
    <div class="stack">
      <table>
        <tbody>
          {#each history as item}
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
              history = []
              remember(recordKey, [])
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
