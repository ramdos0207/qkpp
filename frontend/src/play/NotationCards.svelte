<script lang="ts">
  import Card from '../Card.svelte'
  import Expression from './Expression.svelte'
  import { draft, numeric, writePlay } from './draft'
  import { exchange, type Selection } from './sequence'

  export let selection: Selection
  export let hand: string[]
  export let order: number[]
  export let symbolsOnly: boolean
  export let numbers = false
  export let base: number
  export let replace: (text: string) => void

  let slot = -1
  $: tokens = selection.tokens
  $: line = draft(tokens, hand, selection.declared, base, symbolsOnly)
  $: used = new Set(tokens.filter(numeric))
  $: options = suitsFor(hand, order, used)
  $: target = tokens[slot]
  $: changeable = tokens.some((t) => numeric(t) && options.get(hand[t][0])!.length > 1)

  // Keep a free copy of a suit ahead of a card already used in a different
  // position. With duplicate decks, suits are options, not unique card IDs.
  function suitsFor(cards: string[], ids: number[], taken: Set<number>) {
    const result = new Map<string, number[]>()
    for (const i of ids) {
      const card = cards[i]
      if (!card) continue
      const list = result.get(card[0]) ?? []
      const j = list.findIndex((n) => cards[n] === card)
      if (j < 0) list.push(i)
      else if (taken.has(list[j]) && !taken.has(i)) list[j] = i
      result.set(card[0], list)
    }
    return result
  }
  function choose(id: number) {
    if (numeric(target) && hand[target] !== hand[id]) {
      replace(
        writePlay(
          exchange(tokens, target, id),
          hand,
          selection.declared,
          symbolsOnly,
          true,
          numbers,
        ),
      )
    }
    slot = -1
  }
</script>

<div class="draft">
  <div class="scroll cards" role="group" aria-label="入力した札">
    {#each tokens as t, i}
      {#if numeric(t)}
        {#if options.get(hand[t][0])!.length > 1}
          <button
            type="button"
            class="bare"
            class:active={i === slot}
            aria-pressed={i === slot}
            aria-label={tokens.slice(0, i + 1).filter(numeric).length + '枚目のスートを変更'}
            on:click={() => (slot = slot === i ? -1 : i)}
          >
            <Card card={hand[t]} size={40} />
          </button>
        {:else}
          <Card card={hand[t]} size={40} />
        {/if}
      {:else}
        <small>{t === '*' ? '×' : t === '^' ? '指数' : '='}</small>
      {/if}
    {/each}
  </div>
  {#if !symbolsOnly}
    <div class="num scroll"><Expression text={line.text} /></div>
  {/if}
  {#if numeric(target)}
    <div class="row">
      {#each options.get(hand[target][0])! as id}
        <button
          type="button"
          class="bare"
          class:active={hand[target] === hand[id]}
          aria-pressed={hand[target] === hand[id]}
          on:click={() => choose(id)}
        >
          <Card card={hand[id]} size={44} />
        </button>
      {/each}
    </div>
    <small class="muted">使う札を選んでください。ほかの位置で選択済みなら入れ替えます。</small>
  {:else if changeable}
    <small class="muted">線のある札を押してスートを変更できます。</small>
  {/if}
</div>

<style>
  .draft {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 8px;
    padding: 8px 12px;
    background: var(--surface);
    border-radius: var(--radius);
  }
  .cards {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 4px;
  }
  .cards button {
    position: relative;
    flex-shrink: 0;
  }
  .cards button::after {
    content: '';
    position: absolute;
    bottom: -4px;
    width: 24px;
    height: 2px;
    background: var(--accent);
  }
  .cards button.active::after {
    display: none;
  }
  button.active {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .num {
    font-size: var(--lg);
    font-weight: 700;
  }
</style>
