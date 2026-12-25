<script lang="ts">
  import { Delete } from '@lucide/svelte'
  import { prefs, sound } from '../app'
  import { label, ranks } from './notation'

  interface Props {
    value: string
    handOnly?: boolean
    placeholder?: string
    title?: string
    disabled?: boolean
  }

  let {
    value = $bindable(),
    handOnly = false,
    placeholder = '',
    title = '調べる数',
    disabled = false,
  }: Props = $props()
  const maxlength = 128
  let field = $state<HTMLInputElement>()!
  function keepFocus(event: MouseEvent) {
    event.preventDefault()
  }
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
      <button type="button" {disabled} onmousedown={keepFocus} onclick={() => press(rank)}>
        {label(rank, $prefs.notation === 'numbers')}
      </button>
    {/each}
  </div>
  <div class="extras">
    {#if !handOnly}
      <button type="button" {disabled} onmousedown={keepFocus} onclick={() => press('0')}>
        0
      </button>
      <button type="button" {disabled} onmousedown={keepFocus} onclick={() => press('=')}>
        =
      </button>
      <button type="button" {disabled} onmousedown={keepFocus} onclick={() => press('*')}>
        ×
      </button>
      <button
        type="button"
        {disabled}
        aria-label="xⁿ（累乗）"
        onmousedown={keepFocus}
        onclick={() => press('^')}
      >
        xⁿ
      </button>
    {/if}
    <button
      type="button"
      {disabled}
      aria-label="1文字消す"
      onmousedown={keepFocus}
      onclick={() => press('erase')}
    >
      <Delete size={20} />
    </button>
    <button type="button" {disabled} onmousedown={keepFocus} onclick={() => press('clear')}>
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
    font-size: var(--sm);
    font-weight: 700;
  }
  input {
    width: 100%;
    min-width: 0;
    font-size: var(--xl);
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
    padding: 4px 0;
    min-height: 44px;
    font-size: var(--lg);
    white-space: nowrap;
    letter-spacing: 0;
    background: var(--bg);
  }
  .extras button:last-child {
    grid-column: span 2;
    font-size: var(--sm);
  }
</style>
