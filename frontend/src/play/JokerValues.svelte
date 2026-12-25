<script lang="ts">
  import type { Snippet } from 'svelte'
  import { numeric, type Declared, type Token } from './draft'

  interface Props {
    tokens: Token[]
    hand: string[]
    declared: Declared
    change: (next: Declared) => void
    children?: Snippet
  }

  let { tokens, hand, declared, change, children }: Props = $props()
  const indices = $derived(tokens.filter(numeric))
  const jokers = $derived(indices.filter((i) => hand[i] === 'X'))

  function choose(index: number, value: string) {
    const next = { ...declared }
    if (value === '') delete next[index]
    else next[index] = Number(value)
    change(next)
  }
</script>

{#if jokers.length}
  <div class="row declarations">
    {@render children?.()}
    {#each jokers as idx (idx)}
      {@const pos = tokens.indexOf(idx)}
      <label class="row joker">
        {indices.indexOf(idx) + 1}枚目のX
        <select value={declared[idx] ?? ''} onchange={(e) => choose(idx, e.currentTarget.value)}>
          <option value="">未定</option>
          {#each Array(14) as _, val}
            <option value={val} disabled={val === 0 && (pos === 0 || !numeric(tokens[pos - 1]))}>
              {val}
            </option>
          {/each}
        </select>
      </label>
    {/each}
  </div>
{/if}

<style>
  .joker {
    font-size: var(--sm);
    font-weight: 700;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    flex: 0 1 6.5rem;
    gap: 4px;
  }
  .declarations {
    max-height: 160px;
    overflow-y: auto;
    padding: 4px;
    margin: -4px;
  }
  .joker select {
    width: 100%;
    min-width: 0;
    padding-inline: 4px;
  }
  @media (max-width: 767px) {
    .declarations {
      max-height: 152px;
    }
    .joker {
      display: flex;
      flex-wrap: nowrap;
      white-space: nowrap;
      flex: 0 1 calc(50% - 4px);
    }
    .joker select {
      width: auto;
      flex: 1;
    }
  }
</style>
