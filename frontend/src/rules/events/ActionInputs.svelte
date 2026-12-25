<script lang="ts">
  import { Plus } from '@lucide/svelte'
  import { tick } from 'svelte'
  import EntryButtons from './EntryButtons.svelte'
  import FunctionPicker from './FunctionPicker.svelte'
  import Identifier from './Identifier.svelte'
  import type { Data, Editor } from './preset-editor'

  interface Props {
    action: Data
    editor: Editor
  }

  let { action, editor }: Props = $props()
  const types: Record<string, string> = {
    cards: '札',
    player: '相手',
    integer: '整数',
    checkbox: 'チェック',
    select: '選択肢',
    repeat: '繰り返し',
  }
  let open: Record<string, boolean> = $state(Object.create(null))
  const ranks = Array.from('A23456789TJQKX')

  function uniqueName(list: Data[], type: string) {
    let name = type
    for (let n = 2; list.some((f) => f.name === name); n++) name = type + n
    return name
  }
  function field(type: string, list: Data[]) {
    const f: Data = { name: uniqueName(list, type), type, label: types[type] }
    if (type === 'select') f.options = [0, 1]
    if (type === 'repeat') f.fields = [field('cards', [])]
    return f
  }
  async function add(button: HTMLButtonElement, owner: Data, key: string, type: string) {
    const container = button.closest('.fields')!
    const list = (owner[key] ??= [])
    list.push(field(type, list))
    editor.commit()
    await tick()
    const added =
      container.querySelectorAll<HTMLDetailsElement>(':scope > details')[list.length - 1]
    if (!added) return
    added.open = true
    added.querySelector('input')?.focus()
  }
  function changeType(f: Data, list: Data[], type: string) {
    const defaults = field(type, list)
    if (f.name === 'cards') f.name = defaults.name
    if (f.label === types[f.type]) f.label = defaults.label
    delete f.fields
    delete f.options
    delete f.declaration
    if (type === 'repeat') delete f.required
    if (defaults.fields) f.fields = defaults.fields
    if (defaults.options) f.options = defaults.options
    f.type = type
    editor.commit()
  }
  function option(list: (number | Data)[], index: number, value: number, label: string) {
    list[index] = label ? { value, label } : value
    editor.commit()
  }
</script>

<h3>手番の入力欄</h3>
{@render fields(action, 'inputs')}

{#snippet fields(owner: Data, key: 'inputs' | 'fields')}
  {@const list = (owner[key] ?? []) as Data[]}
  {@const choices = Object.keys(types).filter((t) => key === 'inputs' || t !== 'repeat')}
  <div class="fields stack">
    {#each list as f, i}
      {@const path = (key === 'inputs' ? '' : owner.name + '.') + f.name}
      <details bind:open={open[path]}>
        <summary>
          {(typeof f.label === 'string' && f.label) || f.name}
          <small class="muted">{f.name} ・ {types[f.type]}</small>
        </summary>
        <div class="stack body">
          <div class="order">
            <EntryButtons
              label={f.name + '欄'}
              index={i}
              count={list.length}
              move={(to) => editor.move(list, i, to)}
            />
          </div>
          <div class="grid">
            <Identifier
              label="入力名"
              value={f.name}
              kind="field"
              used={list.map((other) => other.name).concat(f.type === 'cards' ? [] : ['cards'])}
              change={(v) => {
                open[(key === 'inputs' ? '' : owner.name + '.') + v] = true
                delete open[path]
                editor.set(f, 'name', v)
              }}
            />
            <label class="field">
              入力の種類<select
                value={f.type}
                onchange={(e) => changeType(f, list, e.currentTarget.value)}
              >
                {#each choices as type}<option value={type}>{types[type]}</option>{/each}
              </select>
            </label>
            <FunctionPicker {editor} row={f} key="label" label="ラベル" />
            <FunctionPicker {editor} row={f} key="visible" label="欄の表示条件" />
            {#if f.type !== 'repeat'}
              <FunctionPicker {editor} row={f} key="required" label="必須条件" />
            {/if}
          </div>
          <div class="grid">
            <FunctionPicker {editor} row={f} key="min" label="下限" />
            <FunctionPicker {editor} row={f} key="max" label="上限" />
          </div>
          {#if f.type === 'cards'}
            <label class="check">
              <input
                type="checkbox"
                checked={!!f.declaration}
                onchange={(e) =>
                  editor.set(
                    f,
                    'declaration',
                    e.currentTarget.checked ? { rank: 14, min: 0, max: 13 } : null,
                  )}
              />
              札ごとに宣言値を入力する
            </label>
            {#if f.declaration}
              {@const d = f.declaration}
              <div class="grid">
                <label class="field">
                  宣言する札<select
                    value={d.rank}
                    onchange={(e) => editor.set(d, 'rank', +e.currentTarget.value)}
                  >
                    {#each ranks as rank, j}<option value={j + 1}>{rank}</option>{/each}
                  </select>
                </label>
                {#each ['min', 'max'] as k}
                  <label class="field">
                    {k === 'min' ? '宣言の最小値' : '宣言の最大値'}
                    <input
                      type="number"
                      value={d[k]}
                      min="0"
                      max="2147483647"
                      onchange={(e) => editor.set(d, k, +e.currentTarget.value)}
                    />
                  </label>
                {/each}
                <FunctionPicker {editor} row={d} key="visible" label="宣言の表示条件" />
                <FunctionPicker {editor} row={d} key="required" label="宣言の必須条件" />
              </div>
              {#if d.min < 0 || d.max < d.min || d.max - d.min > 255 || d.max > 2147483647}
                <small class="error">
                  宣言の範囲を0以上、最大2147483647までの連続する256個以内の整数にしてください。
                </small>
              {/if}
            {/if}
          {:else if f.type === 'select'}
            <FunctionPicker {editor} row={f} key="options" label="選択肢" />
            {#if Array.isArray(f.options)}
              {#each f.options as item, j}
                {@const value = item.value ?? item}
                <div class="row option">
                  <label class="field">
                    <span class:sr-only={j > 0}>値</span><input
                      type="number"
                      {value}
                      min="-2147483648"
                      max="2147483647"
                      onchange={(e) => option(f.options, j, +e.currentTarget.value, item.label)}
                    />
                  </label>
                  <label class="field">
                    <span class:sr-only={j > 0}>表示名</span><input
                      value={item.label ?? ''}
                      placeholder={String(value)}
                      onchange={(e) => option(f.options, j, value, e.currentTarget.value)}
                    />
                  </label>
                  <EntryButtons
                    label={'選択肢' + (j + 1)}
                    index={j}
                    count={f.options.length}
                    move={(to) => editor.move(f.options, j, to)}
                  />
                </div>
              {/each}
              <button onclick={() => editor.set(f, 'options', [...f.options, f.options.length])}>
                選択肢を追加
              </button>
            {/if}
          {:else if f.type === 'repeat' && key === 'inputs'}
            <h4>1行分の入力欄</h4>
            {#if !f.fields?.length}<small class="error">
                行の中に入力欄を1つ以上追加してください。
              </small>{/if}
            {@render fields(f, 'fields')}
          {/if}
        </div>
      </details>
    {/each}
    {#if key === 'inputs' && owner.id === 'play' && !list.some((f) => f.name === 'cards')}
      <small class="muted">cards 欄を省略すると、出す札を1枚以上選ぶ欄が自動で付きます。</small>
    {/if}
    <div class="row">
      {#each choices as type}
        <button
          disabled={list.length >= 32}
          onclick={(e) => add(e.currentTarget, owner, key, type)}
        >
          <Plus size={16} />{types[type]}
        </button>
      {/each}
    </div>
  </div>
{/snippet}

<style>
  .fields {
    gap: 8px;
  }
  details {
    background: var(--surface);
    border-radius: var(--radius);
  }
  details details {
    background: var(--bg);
  }
  summary {
    padding: 12px;
  }
  .body {
    padding: 0 12px 12px;
  }
  .order {
    display: flex;
    justify-content: end;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(11rem, 100%), 1fr));
    gap: 12px;
    align-items: start;
  }
  .option {
    align-items: end;
  }
  .option label {
    flex: 1 1 7rem;
  }
</style>
