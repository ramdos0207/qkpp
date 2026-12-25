<script lang="ts">
  import { X } from '@lucide/svelte'
  import { tick } from 'svelte'
  import { identifierError } from './identifier'

  interface Props {
    params: Record<string, unknown>
    labels: Record<string, string>
    change: (next: Record<string, unknown>) => void
    invalid: boolean
  }

  let { params, labels, change, invalid = $bindable() }: Props = $props()

  let includeBasic = $state(false)
  type Row = { key: string; value: string; original?: string; asText?: boolean }
  const empty = (): Row => ({ key: '', value: '' })
  const blank = (row: Row) => !row.key && !row.value
  function isCustom(values: typeof params, key: string) {
    return (
      (includeBasic || !Object.hasOwn(labels, key)) &&
      ['string', 'number', 'boolean'].includes(typeof values[key])
    )
  }
  const custom = (values: typeof params) =>
    Object.keys(values).filter((key) => isCustom(values, key))
  let rows: Row[] = $state([])
  let signature = ''
  let keys: HTMLInputElement[] = $state([])
  let inputs: HTMLInputElement[] = $state([])

  // A TOML reparse also happens when unrelated settings change. Keep unfinished
  // rows unless the custom parameters themselves changed (including undo).
  function sync(values: typeof params, showAll: boolean) {
    const names = custom(values)
    const next = JSON.stringify([showAll, names.map((key) => [key, values[key]])])
    if (next === signature) return
    signature = next
    rows = [
      ...names.map((key) => ({
        key,
        original: key,
        value: String(values[key]),
        asText:
          typeof values[key] === 'string' && typeof parseValue(String(values[key])) !== 'string',
      })),
      empty(),
    ]
  }
  $effect(() => {
    sync(params, includeBasic)
  })

  function issue(row: Row, all: Row[], values: typeof params) {
    if (blank(row)) return ''
    if (!row.key) return '初期値に対応するキーを入力してください。'
    if (row.key !== row.original) {
      const error = identifierError(row.key, 'キー')
      if (error) return error
    }
    if (
      all.some((other) => other !== row && other.key === row.key) ||
      (Object.hasOwn(values, row.key) && !isCustom(values, row.key))
    )
      return 'このキーは使用中です。別のキーを入力してください。'
    return ''
  }
  const errors = $derived(rows.map((row) => issue(row, rows, params)))
  $effect(() => {
    invalid = errors.some(Boolean)
  })

  function input(row: Row, field: 'key' | 'value', value: string) {
    row[field] = value
    rows = rows.filter((r) => r === row || !blank(r))
    if (!blank(rows[rows.length - 1])) rows = [...rows, empty()]
  }
  function parseValue(value: string) {
    if (value === 'true' || value === 'false') return value === 'true'
    if (/^-?\d+$/.test(value) && Number.isSafeInteger(Number(value))) return Number(value)
    return value
  }
  function apply() {
    if (rows.some((row) => issue(row, rows, params))) return
    const next = { ...params }
    for (const name of custom(params)) delete next[name]
    for (const row of rows) {
      if (!blank(row)) next[row.key] = row.asText ? row.value : parseValue(row.value)
    }
    if (
      Object.keys(next).length !== Object.keys(params).length ||
      Object.keys(next).some((key) => next[key] !== params[key])
    )
      change(next)
  }
  async function remove(i: number) {
    rows = rows.filter((_, j) => i !== j)
    apply()
    await tick()
    keys[Math.min(i, rows.length - 1)]?.focus()
  }
  function enter(e: KeyboardEvent, i: number) {
    if (e.key !== 'Enter' || e.isComposing) return
    e.preventDefault()
    if (!rows[i].key) keys[i].focus()
    else if (e.currentTarget === keys[i] && !rows[i].value) inputs[i].focus()
    else keys[i + 1]?.focus()
  }
</script>

<section class="stack" aria-label="追加の設定">
  <h2>追加の設定</h2>
  <label class="check">
    <input type="checkbox" disabled={invalid} bind:checked={includeBasic} />
    基本項目のキーと値も編集する
  </label>
  {#each rows as row, i}
    <div
      class="pair"
      role="group"
      aria-label={i + 1 + '行目'}
      onfocusout={(e) => {
        if (!e.currentTarget.contains(e.relatedTarget as Node | null)) apply()
      }}
    >
      <label class="field">
        <span class:sr-only={!!i}>キー</span>
        <input
          bind:this={keys[i]}
          value={row.key}
          spellcheck="false"
          autocapitalize="off"
          aria-invalid={!!errors[i]}
          aria-describedby={errors[i] ? 'param-error-' + i : undefined}
          oninput={(e) => input(row, 'key', e.currentTarget.value)}
          onkeydown={(e) => enter(e, i)}
        />
      </label>
      <label class="field">
        <span class:sr-only={!!i}>初期値</span>
        <input
          bind:this={inputs[i]}
          value={row.value}
          oninput={(e) => input(row, 'value', e.currentTarget.value)}
          onkeydown={(e) => enter(e, i)}
        />
      </label>
      {#if !blank(row)}
        <button
          class="icon"
          aria-label={(row.key || i + 1 + '行目') + 'を削除'}
          onclick={() => remove(i)}
        >
          <X size={16} />
        </button>
      {/if}
      {#if typeof parseValue(row.value) !== 'string'}
        <label class="check text">
          <input type="checkbox" bind:checked={row.asText} />文字列として保存する
        </label>
      {/if}
      {#if errors[i]}<small
          id={'param-error-' + i}
          class:error={!!row.key}
          class:muted={!row.key}
          role="status"
        >
          {errors[i]}
        </small>{/if}
    </div>
  {/each}
  <small class="muted">整数と true、false 以外は文字列として params に保存します。</small>
</section>

<style>
  section {
    padding-top: 16px;
    border-top: 2px solid var(--line);
    gap: 8px;
  }
  .pair {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr) 44px;
    align-items: end;
    gap: 8px;
  }
  .pair .text,
  .pair small {
    grid-column: 1 / -1;
  }
</style>
