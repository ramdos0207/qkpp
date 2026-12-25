<script lang="ts">
  import { prefs } from '../../app'
  import { clockText, renderBase } from '../../play/draft'
  import { opening } from '../../play/mode'
  import { drawableCount, isClassic, type Settings } from '../types'
  import type { EventView } from './types'
  import FieldCards from './FieldCards.svelte'

  interface Props {
    view: EventView
    seat: number
    settings: Settings | undefined
    remaining: number | undefined
    status: string
    personal: boolean
  }

  let { view, seat, settings, remaining, status, personal }: Props = $props()

  const current = $derived(view.field.at(-1))
  const game = $derived(view.displays.filter((d) => d.position === 'game'))
  const revolution = $derived(game.some((d) => d.id === 'revolution'))
  const numbers = $derived(settings != null && !isClassic(settings))
  const base = $derived(settings?.base ?? 10)
  const mine = $derived(!status && !view.ranks.length && view.turn === seat)
  const turn = $derived(
    status ||
      (view.ranks.length
        ? '終局'
        : (mine && personal ? 'あなた' : view.names[view.turn]) + 'の手番'),
  )
</script>

<section
  class="pile felt"
  class:revolution
  class:compact={$prefs.tableDensity === 'compact'}
  class:adaptive={$prefs.tableDensity === 'auto'}
  aria-label="場"
>
  <div class="spread">
    <div class="row" aria-live="polite">
      <strong class:status-dot={mine}>{turn}</strong>
      {#each game as d}
        <strong class:flip={d.id === 'revolution'}>{d.label ?? ''} {d.value ?? ''}</strong>
      {/each}
      {#if view.seriesFinished}<strong>連戦終了</strong>{/if}
    </div>
    {#if remaining != null}
      <b class="num clock" class:urgent={remaining <= 10000} role="timer">
        <small>残り</small>
        {clockText(remaining)}
      </b>
    {/if}
  </div>
  <div class="center" aria-live="polite">
    {#if current}
      <FieldCards play={current} {numbers} />
    {:else}
      <strong class="empty-title">場は空です</strong>
      {#if settings && !view.ranks.length && $prefs.smartHints}
        <small>{opening(settings)}</small>
      {/if}
    {/if}
    {#each view.displays.filter((d) => d.position === 'field') as d}
      {#if numbers && d.id === 'number'}
        <div class="value num scroll">
          {d.label} <strong>{renderBase(d.value, base)}</strong>
          {#if base !== 10}
            （{base}進数）{#if $prefs.decimal}
              = {d.value}{/if}
          {/if}
        </div>
      {:else}
        <strong>{d.label ?? ''} {d.value ?? ''}</strong>
      {/if}
    {/each}
    {#if current && numbers && $prefs.smartHints && !view.ranks.length}
      <small>{current.cards.length}枚で、これより{revolution ? '小さい' : '大きい'}数</small>
    {/if}
  </div>
  <div class="spread foot">
    {#if current}
      <span>
        {current.seat == null ? '場の札' : view.names[current.seat] + 'の札'}　<b class="num">
          {current.cards.length}枚
        </b>
      </span>
    {/if}
    {#if !settings || numbers}
      <div class="row stock">
        <span class="num">山札 {view.deck.length}枚</span>
        {#if settings}
          <strong class="num">引ける枚数 {drawableCount(settings, view)}枚</strong>
        {/if}
      </div>
    {/if}
  </div>
</section>

<style>
  .pile {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: auto 1fr auto;
    gap: 4px;
    padding: 12px 16px;
    min-height: 240px;
    line-height: 1.4;
  }
  .spread {
    gap: 4px 8px;
  }
  .clock {
    font-size: var(--xl);
  }
  .clock small,
  .foot,
  .value {
    font-size: var(--sm);
  }
  .urgent {
    padding: 4px 8px;
    border-radius: var(--radius);
    background: var(--yellow);
    color: var(--black);
  }
  .center {
    display: flex;
    flex-direction: column;
    justify-content: center;
    align-items: center;
    text-align: center;
  }
  .empty-title {
    font-size: var(--xl);
    margin-bottom: 8px;
  }
  .value strong {
    font-size: var(--xxl);
    vertical-align: middle;
    margin-left: 8px;
  }
  .stock {
    margin-left: auto;
    justify-content: flex-end;
    gap: 4px 12px;
  }
  .adaptive {
    min-height: clamp(156px, 27dvh, 240px);
  }
  .compact {
    min-height: 156px;
    padding: 8px 12px;
  }
  @media (max-width: 767px) {
    .pile {
      min-height: 204px;
      padding: 12px;
    }
    .adaptive,
    .compact {
      min-height: 144px;
      padding: 8px 12px;
    }
    .clock {
      font-size: var(--lg);
    }
    .foot {
      font-size: var(--xs);
    }
    .value strong {
      font-size: var(--xl);
    }
  }
</style>
