<script lang="ts">
  import Card from '../Card.svelte'
  import type { Candidate } from '../rules/types'
  import { compose, draft, numeric, renderBase } from './draft'
  import Expression from './Expression.svelte'

  export let candidate: Candidate
  export let classic: boolean
  export let base: number
  export let pause: () => void
  export let inspect: (value: string) => void

  $: action = candidate.action
  $: cards = [
    ...(action.cards ?? []),
    ...(action.factors ?? []).flatMap((f) => [...f.cards, ...f.exponent]),
  ]
  $: played = compose(cards, action)
  $: made = draft(played.tokens, cards, played.declared, base, classic)
  $: value = classic ? '' : renderBase(candidate.value, base)
</script>

<details
  on:toggle={(e) => {
    if (e.currentTarget.open) pause()
  }}
>
  <summary class="num scroll">
    {candidate.text}
    {#if value && value !== candidate.text}
      <small>（{value}）</small>
    {/if}
  </summary>
  <div class="cards scroll">
    {#each played.tokens as token}
      {#if numeric(token)}
        <Card card={cards[token]} size={36} />
      {:else}
        <small>{token === '*' ? '×' : token === '^' ? '指数' : '='}</small>
      {/if}
    {/each}
  </div>
  {#if value && value !== 'X'}
    <div class="scroll"><Expression text={made.text} /></div>
    <button class="link" on:click={() => inspect(candidate.value)}>数の性質を見る</button>
  {/if}
</details>

<style>
  summary {
    list-style-position: inside;
    padding-block: 4px;
  }
  summary small {
    font-weight: 400;
  }
  summary:focus-visible {
    outline-offset: -2px;
  }
  .cards {
    display: flex;
    align-items: center;
    gap: 4px;
    padding-block: 8px;
  }
  button.link {
    min-height: 32px;
  }
</style>
