<script lang="ts">
  import Card from '../Card.svelte'
  import type { Action } from '../rules/types'
  import { numeric } from './draft'
  import { played } from './highlights'
  import Expression from './Expression.svelte'

  interface Props {
    action: Action
    classic: boolean
    base: number
    size?: number
  }

  let { action, classic, base, size = 36 }: Props = $props()

  const line = $derived(played(action, classic, base))
</script>

<div class="cards scroll">
  {#each line.tokens as token}
    {#if numeric(token)}
      <Card card={line.cards[token]} {size} />
    {:else}
      <small>{token === '*' ? '×' : token === '^' ? '指数' : '='}</small>
    {/if}
  {/each}
</div>
{#if !classic && line.text && line.text !== 'X'}
  <div class="scroll number">
    <Expression text={line.text} />
    {#if base !== 10}<small>（{base}進数）</small>{/if}
  </div>
{/if}

<style>
  .cards {
    display: flex;
    align-items: center;
    white-space: nowrap;
    gap: 4px;
    padding-block: 8px;
  }
  .number {
    font-weight: 700;
    padding-top: 4px;
    line-height: 1.4;
    white-space: nowrap;
  }
  .number small {
    font-weight: 400;
  }
</style>
