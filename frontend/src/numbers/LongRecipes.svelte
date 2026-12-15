<script lang="ts">
  import { prefs } from '../app'
  import Card from '../Card.svelte'
  import { label } from './notation'
  import { longRecipes } from './compute'

  export let number: string
  export let count: string
  export let initial: string[]
  export let achieved: Set<string>

  // Adjacent rows come from a single Wasm page. Render one complete recipe
  // and up to 24 cards at a time even if the entry has hundreds of digits.
  const total = BigInt(count)
  const size = BigInt(initial.length || 1)
  let rows = initial
  let start = 0n
  let index = 0n
  let target = ''
  let cardStart = 0
  let busy = false
  let error = ''
  $: recipe = rows[Number(index - start)]
  $: cards = recipe?.slice(cardStart, cardStart + 24)

  async function select(next: bigint) {
    if (busy) return
    if (next < 0n || next >= total) {
      error = '指定した並びはありません。1から総数までの整数を入力してください。'
      return
    }
    error = ''
    busy = true
    try {
      const offset = (next / size) * size
      if (start !== offset) {
        rows = offset ? (await longRecipes(number, offset)).recipes : initial
        start = offset
      }
      index = next
      target = ''
      cardStart = 0
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = false
    }
  }
  function jump() {
    const text = target.normalize('NFKC').trim()
    void select(/^\d+$/.test(text) ? BigInt(text) - 1n : -1n)
  }
</script>

<section class="stack" aria-label="札での作り方">
  <h3 class="number">札での作り方　{count}通り</h3>
  {#if recipe}
    {#if total > 1n}
      <div class="row">
        <button disabled={busy || !index} on:click={() => select(0n)}>最初へ</button>
        <button disabled={busy || !index} on:click={() => select(index - 1n)}>前へ</button>
        <button disabled={busy || index + 1n === total} on:click={() => select(index + 1n)}>
          次へ
        </button>
        <button disabled={busy || index + 1n === total} on:click={() => select(total - 1n)}>
          最後へ
        </button>
      </div>
      {#if total > size}
        <form class="row" on:submit|preventDefault={jump}>
          <input
            aria-label="並びの番号"
            inputmode="numeric"
            maxlength="108"
            placeholder="並びの番号"
            bind:value={target}
          />
          <button disabled={busy || !target}>通り目へ</button>
        </form>
      {/if}
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <div class="stack">
      <b class="number" aria-live="polite">
        {index + 1n}通り目　{recipe.length}枚
        {#if achieved.has(recipe)}<span class="accent">達成</span>{/if}
      </b>
      <p class="number">
        {#if $prefs.notation === 'numbers'}
          {Array.from(recipe, (c) => label(c, true)).join('・')}
        {:else}{recipe}{/if}
      </p>
      <div class="row">
        {#each cards as card}<Card {card} size={36} />{/each}
      </div>
      {#if recipe.length > cards.length}
        <div class="spread">
          <small class="num">{cardStart + 1}〜{cardStart + cards.length}枚目</small>
          <div class="row">
            <button disabled={!cardStart} on:click={() => (cardStart -= 24)}>前の札</button>
            <button
              disabled={cardStart + cards.length >= recipe.length}
              on:click={() => (cardStart += 24)}
            >
              次の札
            </button>
          </div>
        </div>
      {/if}
    </div>
  {:else}
    <p class="muted">ジョーカーを使わずに作れる並びはありません。</p>
  {/if}
</section>

<style>
  input {
    flex: 1 1 120px;
    min-width: 0;
  }
  .number {
    overflow-wrap: anywhere;
  }
</style>
