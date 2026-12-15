<script lang="ts">
  import Card from '../Card.svelte'
  import { prefs, sound } from '../app'
  import {
    canSeparate,
    draft,
    numeric,
    sorted,
    without,
    type Token,
    type Declared,
  } from '../play/draft'
  import Expression from '../play/Expression.svelte'
  import type { Action } from '../rules/types'

  export let cards: string[]
  export let send: (action: Action) => void
  export let canPass = false
  export let canDraw = false
  export let classic = false
  export let disabled = false
  export let operators = true
  export let drawLabel = '引く'
  export let playLabel = '出す'
  let tokens: Token[] = []
  let declared: Declared = {}
  let previous = ''
  $: if (previous !== cards.join(',')) {
    previous = cards.join(',')
    clear()
  }
  $: form = draft(tokens, cards, declared, 10, classic)
  $: order = sorted(cards, $prefs.sort, [], classic)
  function clear() {
    tokens = []
    declared = {}
  }
  function select(i: number) {
    if (disabled) return
    sound('card')
    if (tokens.includes(i)) {
      tokens = without(tokens, i)
      delete declared[i]
      declared = { ...declared }
    } else tokens = [...tokens, i]
  }
  function operator(op: '=' | '*' | '^') {
    if (disabled || classic || !operators || !canSeparate(tokens, op)) return
    tokens = [...tokens, op]
  }
  function play() {
    if (!form.complete || disabled) return
    send(form.action)
    clear()
  }
  function keypress(event: KeyboardEvent) {
    if (
      !$prefs.keys ||
      event.defaultPrevented ||
      event.repeat ||
      disabled ||
      event.ctrlKey ||
      event.altKey ||
      event.metaKey
    )
      return
    if (document.querySelector('dialog[open]')) return
    const target = event.target
    if (target instanceof HTMLElement && target.closest('input,select,textarea,[contenteditable]'))
      return
    const key = event.key
    if (key === $prefs.playKey && form.complete) play()
    else if (key === $prefs.drawKey && canDraw) send({ type: 'draw' })
    else if (key === $prefs.passKey && canPass) send({ type: 'pass' })
    else if (key === 'Backspace') tokens = tokens.slice(0, -1)
    else if (key === 'Escape') clear()
    else if (key === '=' || key === '*' || key === '^') operator(key)
    else {
      const i = order.find(
        (i) => cards[i][0] === (key === '1' ? 'A' : key.toUpperCase()) && !tokens.includes(i),
      )
      if (i === undefined) return
      select(i)
    }
    event.preventDefault()
  }
</script>

<svelte:window on:keydown={keypress} />
<div class="stack hand">
  <div class="spread choice">
    <div class="scroll">
      {#if tokens.length}
        <strong class="picked"><Expression text={form.text} /></strong>
      {:else}<span class="muted">出す順に札を選んでください。</span>{/if}
    </div>
    {#if tokens.length}
      <button class="link" on:click={clear} {disabled}>選択を解除</button>
    {/if}
  </div>
  {#if form.needs.length}
    <div class="row">
      {#each form.needs as i, k}
        <label class="field">
          X{k + 1}
          <select bind:value={declared[i]} {disabled}>
            <option value={undefined}>指定</option>
            {#each Array(14) as _, rank}<option value={rank}>{rank}</option>{/each}
          </select>
        </label>
      {/each}
      {#if form.leadingZero}<small class="error">
          先頭に0は使えません。別の数を選んでください。
        </small>{/if}
    </div>
  {/if}
  <div class="row cards">
    {#each order as i}
      <button
        type="button"
        class="bare"
        aria-pressed={tokens.includes(i)}
        {disabled}
        on:click={() => select(i)}
      >
        <Card
          card={cards[i]}
          size={Math.round(Math.max(40, Math.min(72, $prefs.cardSize * 0.52)))}
          selected={tokens.includes(i)}
        />
        {#if tokens.includes(i)}<span class="num">
            {tokens.filter(numeric).indexOf(i) + 1}
          </span>{/if}
      </button>
    {/each}
  </div>
  {#if !classic && operators}
    <div class="row ops">
      <button disabled={disabled || !canSeparate(tokens, '=')} on:click={() => operator('=')}>
        合成数出し ＝
      </button>
      <button disabled={disabled || !canSeparate(tokens, '*')} on:click={() => operator('*')}>
        ×
      </button>
      <button disabled={disabled || !canSeparate(tokens, '^')} on:click={() => operator('^')}>
        指数
      </button>
      <button disabled={disabled || !tokens.length} on:click={() => (tokens = tokens.slice(0, -1))}>
        1つ戻す
      </button>
    </div>
  {/if}
  <div class="row actions">
    <button class="primary" disabled={disabled || !form.complete} on:click={play}>
      {playLabel}
    </button>
    {#if canDraw}<button {disabled} on:click={() => send({ type: 'draw' })}>
        {drawLabel}
      </button>{/if}
    {#if canPass}<button {disabled} on:click={() => send({ type: 'pass' })}>パス</button>{/if}
  </div>
</div>

<style>
  .hand {
    background: var(--surface);
    padding: 16px;
    border-radius: var(--large-radius);
  }
  .choice {
    min-height: 40px;
  }
  .picked {
    font-size: var(--xl);
  }
  .cards {
    padding: 8px 0 0;
  }
  .cards button {
    position: relative;
  }
  .cards button span {
    position: absolute;
    bottom: 4px;
    right: 0;
    font-size: var(--xs);
    background: var(--accent-fill);
    color: var(--on-accent);
    border-radius: var(--radius);
    padding: 0 4px;
  }
  .ops button {
    padding: 8px;
  }
  .actions button.primary {
    flex: 1;
    font-size: var(--md);
  }
</style>
