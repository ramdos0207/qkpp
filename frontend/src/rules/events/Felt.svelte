<script lang="ts">
  import { prefs } from '../../app'
  import { clockText, renderBase } from '../../play/draft'
  import { opening } from '../../play/mode'
  import { isClassic, type Settings } from '../types'
  import type { EventView } from './types'
  import FieldCards from './FieldCards.svelte'

  export let view: EventView
  export let seat: number
  export let settings: Settings | undefined
  export let remaining: number | undefined
  export let status: string
  export let personal: boolean

  $: current = view.field.at(-1)
  $: game = view.displays.filter((d) => d.position === 'game')
  $: revolution = game.some((d) => d.id === 'revolution')
  $: numbers = settings != null && !isClassic(settings)
  $: base = settings?.base ?? 10
  $: mine = !status && !view.ranks.length && view.turn === seat
  $: turn =
    status ||
    (view.ranks.length ? '終局' : (mine && personal ? 'あなた' : view.names[view.turn]) + 'の手番')
</script>

<section
  class="pile"
  class:revolution
  class:compact={$prefs.tableDensity === 'compact'}
  class:adaptive={$prefs.tableDensity === 'auto'}
  aria-label="場"
>
  <div class="spread">
    <div class="row" aria-live="polite">
      <strong class:mine>{turn}</strong>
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
    <div class="row stock">
      <span class="num">山札 {view.deck.length}枚</span>
      <span class="num">捨て札 {view.discard.length}枚</span>
    </div>
  </div>
</section>

<style>
  .pile {
    --felt: var(--accent-fill);
    --ink-color: var(--on-accent);
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: auto 1fr auto;
    gap: 4px;
    background: var(--felt);
    color: var(--ink-color);
    padding: 12px 16px;
    border-radius: var(--large-radius);
    min-height: 240px;
    line-height: 1.4;
  }
  .revolution {
    --felt: var(--tertiary);
    --ink-color: var(--on-tertiary);
  }
  .spread {
    gap: 4px 8px;
  }
  .mine,
  .flip,
  .urgent {
    padding: 4px 8px;
    border-radius: var(--radius);
    background: var(--ink-color);
    color: var(--felt);
  }
  .flip {
    border: 2px solid currentColor;
    outline: 2px solid var(--ink-color);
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
    gap: 4px 12px;
    margin-left: auto;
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
