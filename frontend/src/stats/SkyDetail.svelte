<script lang="ts">
  import { ChevronLeft, ChevronRight, X } from '@lucide/svelte'
  import { dateText, numberInfo } from '../app'
  import { sources } from './model'
  import type { Star } from './sky'

  interface Props {
    star: Star
    subject: string
    width: number
    height: number
    close: () => void
    step: (direction: number) => void
    single: boolean
  }

  let { star, subject, width, height, close, step, single }: Props = $props()

  const { n, x, y, entry } = $derived(star)

  // Prefer the side with more room. On narrow screens open above or below the star.
  let panelHeight = $state(0)
  const panelWidth = $derived(Math.min(336, width - 24))
  const beside = $derived(Math.max(x, width - x) >= panelWidth + 36)
  const below = $derived(y < height / 2)
  const available = $derived(
    beside ? height - 24 : Math.min(height - 24, Math.max(120, Math.max(y, height - y) - 36)),
  )
  const left = $derived(
    beside
      ? x < width / 2
        ? x + 24
        : x - panelWidth - 24
      : Math.max(12, Math.min(x - panelWidth / 2, width - panelWidth - 12)),
  )
  const top = $derived(
    Math.max(
      12,
      Math.min(
        beside ? y - panelHeight / 2 : below ? y + 24 : y - panelHeight - 24,
        height - panelHeight - 12,
      ),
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
    <button class="bare" aria-label="詳細を閉じる" onclick={close}><X size={20} /></button>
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
    <button class="icon" aria-label="前の星" disabled={single} onclick={() => step(-1)}>
      <ChevronLeft size={20} />
    </button>
    <button class="primary" onclick={() => numberInfo(n, subject)}>図鑑で見る</button>
    <button class="icon" aria-label="次の星" disabled={single} onclick={() => step(1)}>
      <ChevronRight size={20} />
    </button>
  </div>
</section>

<style>
  .detail {
    position: absolute;
    overflow: auto;
    overscroll-behavior: contain;
    padding: 12px;
    background: var(--bg);
    border: 2px solid var(--line);
    font-size: var(--sm);
    border-radius: calc(var(--radius) + 12px);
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
