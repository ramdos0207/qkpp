<script lang="ts">
  import Card from '../../Card.svelte'
  import { prefs } from '../../app'
  import type { EventView } from './types'

  interface Props {
    play: EventView['field'][number]
    numbers: boolean
    small?: boolean
  }

  let { play, numbers, small = false }: Props = $props()
  let width = $state(640)
  const preferred = $derived(
    $prefs.tableDensity === 'auto'
      ? Math.max(48, Math.min(64, width / 8))
      : $prefs.tableDensity === 'compact'
        ? 48
        : 64,
  )
  const size = $derived(
    small
      ? 40
      : Math.floor(
          Math.max(
            44,
            Math.min((preferred * $prefs.cardSize) / 100, (width + 8) / play.cards.length - 8),
          ),
        ),
  )
</script>

<div class="cards scroll" class:small bind:clientWidth={width}>
  {#each play.cards as card, i}
    {@const value = play.declarations[i]}
    {#if numbers && card === 'X'}
      <Card {card} {size} joker={value} />
    {:else}
      <span class="piece">
        <Card {card} {size} />
        {#if value != null}<b class="num">宣言 {value}</b>{/if}
      </span>
    {/if}
  {/each}
</div>

<style>
  .cards {
    display: flex;
    align-items: start;
    justify-content: safe center;
    gap: 8px;
    padding-block: 4px;
    width: 100%;
  }
  .piece {
    flex: none;
    display: grid;
    justify-items: center;
    font-size: var(--sm);
  }
  .small {
    gap: 4px;
    justify-content: start;
  }
</style>
