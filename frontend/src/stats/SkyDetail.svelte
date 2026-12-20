<script lang="ts">
  import { ChevronLeft, ChevronRight, X } from 'lucide-svelte'
  import { dateText, numberInfo } from '../app'
  import { sources } from './model'
  import type { Star } from './sky'

  export let star: Star
  export let subject: string
  export let width: number
  export let height: number
  export let close: () => void
  export let step: (direction: number) => void
  export let single: boolean

  $: ({ n, x, y, entry } = star)

  // Prefer the side with more room. On narrow screens open above or below the star.
  let panelHeight = 0
  $: panelWidth = Math.min(336, width - 24)
  $: beside = Math.max(x, width - x) >= panelWidth + 36
  $: below = y < height / 2
  $: available = beside
    ? height - 24
    : Math.min(height - 24, Math.max(120, Math.max(y, height - y) - 36))
  $: left = beside
    ? x < width / 2
      ? x + 24
      : x - panelWidth - 24
    : Math.max(12, Math.min(x - panelWidth / 2, width - panelWidth - 12))
  $: top = Math.max(
    12,
    Math.min(
      beside ? y - panelHeight / 2 : below ? y + 24 : y - panelHeight - 24,
      height - panelHeight - 12,
    ),
  )
</script>

<section
  class="detail"
  aria-label="星の詳細"
  bind:offsetHeight={panelHeight}
  style:left={left + 'px'}
  style:top={top + 'px'}
  style:width={panelWidth + 'px'}
  style:max-height={available + 'px'}
  style:transform-origin={x - left + 'px ' + (y - top) + 'px'}
>
  <div class="row heading">
    <div class="row">
      <h2 class="number" class:accent={entry?.prime !== false} class:long={n.length > 16}>{n}</h2>
      <b>{entry?.prime === false ? '合成数' : '素数'}</b>
      {#if entry?.discovery}<b class="status-dot">新種発見</b>
      {:else if entry?.hnp}<b class="accent">実戦で出した</b>{/if}
      <span class="muted">{entry ? entry.count + '回' : '未発見'}</span>
    </div>
    <button class="bare" aria-label="詳細を閉じる" on:click={close}><X size={20} /></button>
  </div>
  {#if entry}
    <div class="encounter">
      <b>最初の出会い</b>
      <p>
        {dateText(entry.first)}　{entry.firstKind === 'play'
          ? '対局で出した'
          : sources[entry.firstKind]}
      </p>
    </div>
  {/if}
  <div class="actions row">
    <button class="icon" aria-label="前の星" disabled={single} on:click={() => step(-1)}>
      <ChevronLeft size={20} />
    </button>
    <button class="primary" on:click={() => numberInfo(n, subject)}>図鑑で見る</button>
    <button class="icon" aria-label="次の星" disabled={single} on:click={() => step(1)}>
      <ChevronRight size={20} />
    </button>
  </div>
</section>

<style>
  .detail {
    position: absolute;
    overflow: auto;
    overscroll-behavior: contain;
    padding: 8px 12px 12px;
    background: var(--bg);
    border: 2px solid var(--line);
    font-size: var(--sm);
    border-radius: var(--large-radius);
    animation: reveal 180ms ease-out;
  }
  @keyframes reveal {
    from {
      opacity: 0;
      transform: scale(0.1);
    }
  }
  .heading {
    flex-wrap: nowrap;
    justify-content: space-between;
    align-items: flex-start;
  }
  h2 {
    font-size: var(--xl);
    word-break: break-all;
  }
  .long {
    font-size: var(--md);
  }
  .heading button {
    position: sticky;
    top: 0;
    flex: none;
    width: 32px;
    height: 32px;
    background: var(--bg);
  }
  .encounter {
    margin-top: 4px;
    line-height: 1.4;
  }
  .actions {
    margin-top: 8px;
    flex-wrap: nowrap;
  }
  .primary {
    flex: 1;
    padding-inline: 4px;
  }
</style>
