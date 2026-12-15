<script lang="ts">
  import { Delete } from 'lucide-svelte'
  import { prefs, sound } from '../app'
  import { label, ranks } from './notation'

  export let value: string
  export let mode: 'number' | 'hand' | 'check' | 'live' = 'number'
  export let placeholder = ''
  export let title = '調べる数'
  export let disabled = false
  export let maxlength = 128
  let field: HTMLInputElement
  function press(key: string) {
    sound('tap')
    const start = field.selectionStart ?? value.length
    const end = field.selectionEnd ?? start
    if (key === 'clear') {
      value = ''
      return
    }
    const from = key === 'erase' && start === end ? Math.max(0, start - 1) : start
    const replacement = key === 'erase' ? '' : key
    const s = value.slice(0, from) + replacement + value.slice(end)
    if (s.length > maxlength) return
    value = s
    const cursor = from + replacement.length
    queueMicrotask(() => field.setSelectionRange(cursor, cursor))
  }
  $: expressions = mode === 'check' || mode === 'live'
</script>

<div class="keypad">
  <label>
    <span>{title}</span>
    <input
      type="text"
      class="num"
      bind:this={field}
      bind:value
      {maxlength}
      {placeholder}
      {disabled}
      autocapitalize="characters"
      spellcheck="false"
      autocomplete="off"
      enterkeyhint="go"
    />
  </label>
  <div class="keys">
    {#each ranks as rank}
      <button type="button" {disabled} on:mousedown|preventDefault on:click={() => press(rank)}>
        {label(rank, $prefs.notation === 'numbers')}
      </button>
    {/each}
  </div>
  <div class="extras">
    {#if mode !== 'hand'}
      <button type="button" {disabled} on:mousedown|preventDefault on:click={() => press('0')}>
        0
      </button>
    {/if}
    {#if expressions}
      <button type="button" {disabled} on:mousedown|preventDefault on:click={() => press('=')}>
        =
      </button>
      <button type="button" {disabled} on:mousedown|preventDefault on:click={() => press('*')}>
        ×
      </button>
      <button
        type="button"
        {disabled}
        aria-label="xⁿ（累乗）"
        on:mousedown|preventDefault
        on:click={() => press('^')}
      >
        xⁿ
      </button>
    {/if}
    <button
      type="button"
      {disabled}
      aria-label="1文字消す"
      on:mousedown|preventDefault
      on:click={() => press('erase')}
    >
      <Delete size={20} />
    </button>
    <button type="button" {disabled} on:mousedown|preventDefault on:click={() => press('clear')}>
      クリア
    </button>
  </div>
</div>

<style>
  .keypad,
  label {
    display: grid;
    gap: 8px;
    min-width: 0;
  }
  label span {
    font-size: 0.875rem;
    font-weight: 700;
  }
  input {
    width: 100%;
    min-width: 0;
    font-size: 1.5rem;
    line-height: 1.4;
    font-weight: 700;
    background: var(--bg);
  }
  .keys,
  .extras {
    display: grid;
    gap: 4px;
    grid-template-columns: repeat(7, minmax(0, 1fr));
  }
  .extras {
    grid-template-columns: none;
    grid-auto-flow: column;
    grid-auto-columns: minmax(0, 1fr);
  }
  button {
    font-variant-numeric: tabular-nums;
    padding: 4px;
    min-height: 44px;
    font-size: 1.25rem;
    letter-spacing: 0;
    background: var(--bg);
  }
  .extras button:last-child {
    grid-column: span 2;
    font-size: 0.875rem;
  }
</style>
