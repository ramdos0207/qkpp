<script lang="ts">
  import { features } from '../features'
  import { ArrowLeft, ArrowRight } from 'lucide-svelte'
  import { numberInfo } from '../app'
  import Played from '../play/Played.svelte'
  import PracticeMove from './PracticeMove.svelte'
  import SheetReplay from './SheetReplay.svelte'
  import type { Score, Step } from './sheet'
  import type { Sheet } from './board'
  import { onMount } from 'svelte'
  import type { SheetSelection } from './sheet-navigation'

  export let text: string
  export let title: string
  export let participant: string | null
  export let score: Score
  export let source: Sheet | undefined
  export let correct: ((line: number) => void) | undefined
  export let resume: SheetSelection | undefined
  export let remember: (selection: SheetSelection) => void
  const kinds = ['すべての手', '出した札', '誤宣言', '合成数出し', 'ジョーカー', 'ドロー', '上がり']
  const seats = score.people
  const steps = score.steps
  const mine = seats.findIndex((p) => p.name === participant)
  let who = resume?.who ?? (steps.some((s) => s.seat === mine) ? mine : -1)
  let kind = resume?.kind ?? 0
  let cursor = resume?.cursor ?? 0
  let picker: HTMLSelectElement
  onMount(() => {
    if (resume) picker?.focus()
  })

  function filter(s: Step, group: number) {
    switch (group) {
      case 1:
        return s.action.type === 'play'
      case 2:
        return s.penalty
      case 3:
        return !!s.action.factors?.length
      case 4:
        return s.action.type === 'play' && s.text.includes('X')
      case 5:
        return s.action.type === 'draw'
      case 6:
        return s.out
      default:
        return true
    }
  }
  function select(n: number) {
    kind = 0
    who = -1
    cursor = n
    picker?.focus()
  }
  function caption(s: Step) {
    switch (s.action.type) {
      case 'pass':
        return 'パス'
      case 'timeout':
        return '時間切れ'
      case 'leave':
        return '途中退出'
      case 'draw':
        return s.drawn.join('') + 'を引く'
      case 'give':
        return s.action.cards?.join('') + 'を渡す'
      case 'discard':
        return s.action.cards?.join('') + 'を捨てる'
      default:
        return s.text
    }
  }
  $: matches = steps.flatMap((s, i) => ((who < 0 || s.seat === who) && filter(s, kind) ? [i] : []))
  $: place = Math.max(0, matches.indexOf(cursor))
  $: index = matches[place]
  $: step = steps[index]
</script>

<div class="stack">
  <div class="spread">
    <h3>手を振り返る</h3>
    <strong class="number">{matches.length} / {steps.length}手</strong>
  </div>
  <div class="filters">
    <label class="field">
      対局者
      <select bind:value={who}>
        <option value={-1}>全員</option>
        {#each seats as p, i}<option value={i}>
            {p.name}{i === mine ? '（自分）' : ''}
          </option>{/each}
      </select>
    </label>
    <label class="field">
      手の種類
      <select bind:value={kind}>
        {#each kinds as name, i}<option value={i}>{name}</option>{/each}
      </select>
    </label>
  </div>
  {#if step}
    <div class="navigation">
      <button
        class="icon"
        aria-label="前の手"
        disabled={place <= 0}
        on:click={() => (cursor = matches[place - 1])}
      >
        <ArrowLeft size={16} />
      </button>
      <select
        class="number"
        aria-label="振り返る手"
        bind:this={picker}
        value={index}
        on:change={(e) => (cursor = Number(e.currentTarget.value))}
      >
        {#each matches as n}
          {@const item = steps[n]}
          <option value={n}>{n + 1}手目　{seats[item.seat].name}　{caption(item)}</option>
        {/each}
      </select>
      <button
        class="icon"
        aria-label="次の手"
        disabled={place >= matches.length - 1}
        on:click={() => (cursor = matches[place + 1])}
      >
        <ArrowRight size={16} />
      </button>
    </div>
    <div class="stack focus">
      <div class="spread" aria-live="polite">
        <strong>{index + 1}手目　{seats[step.seat].name}</strong>
        {#if correct}
          <button class="link" on:click={() => correct?.(step.line)}>
            数譜の{step.line}行目を直す
          </button>
        {:else}<small>数譜の{step.line}行目</small>{/if}
      </div>
      {#if step.action.type === 'play'}
        <Played action={step.action} base={10} classic={false} size={38} />
        <div class="row">
          {#if step.penalty}<span class="error">
              誤宣言　{step.drawn.length ? step.drawn.join('') + 'を引く' : '引く札なし'}
            </span>{/if}
          {#if step.out}<strong>上がり</strong>{/if}
          {#if step.value === 'X'}<span>Xの1枚出し</span>
          {:else}
            {#if step.value.length <= 64}
              <a href={'#/math/lookup/' + step.value} target="_blank" rel="noopener">
                素数判定を別タブで開く
              </a>
            {/if}
            {#if features.stats}<button class="link" on:click={() => numberInfo(step.value)}>
                図鑑で見る
              </button>{/if}
          {/if}
        </div>
        {#key index}<PracticeMove move={step} newTab />{/key}
      {:else}<strong>{caption(step)}</strong>{/if}
    </div>
  {:else}
    <p role="status">該当する手はありません。対局者か手の種類を変えてください。</p>
  {/if}
  {#if seats.length >= 2 && seats.length <= 16}
    <SheetReplay
      {text}
      {title}
      {score}
      {index}
      {select}
      {source}
      {correct}
      resume={resume?.replay}
      remember={(replay) => remember({ who, kind, cursor: index ?? cursor, replay })}
    />
  {:else}
    <p>
      卓で検討するには2〜16人分の札が必要です。手番が来なかった人は、先頭に「後手:()」のように席だけ記録して、残った札を入力してください。
    </p>
  {/if}
</div>

<style>
  .filters,
  .navigation {
    display: grid;
    gap: 8px;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    align-items: center;
  }
  .navigation {
    grid-template-columns: auto minmax(0, 1fr) auto;
  }
  .focus {
    gap: 8px;
    padding: 12px;
    background: var(--surface);
    border-radius: var(--radius);
  }
  select {
    width: 100%;
    min-width: 0;
    text-overflow: ellipsis;
  }
</style>
