<script module lang="ts">
  import sdk from './sdk.as?raw'

  const properties = {
    onClick: { type: 'void', prefix: 'On', empty: '選択してください' },
    notation: { type: 'string', prefix: 'Notation', empty: '自動表記' },
    visible: { type: 'bool', prefix: 'Show', empty: '常に表示（既定）' },
    enabled: { type: 'bool', prefix: 'Can', empty: '常に有効（既定）' },
    required: { type: 'bool', prefix: 'Require', empty: '任意（既定）' },
    label: { type: 'string', prefix: 'Label', empty: '指定なし' },
    value: { type: 'string', prefix: 'Value', empty: '指定なし' },
    min: { type: 'i32', prefix: 'Min', empty: '指定なし' },
    max: { type: 'i32', prefix: 'Max', empty: '指定なし' },
    options: { type: 'i32[]', prefix: 'Choices', empty: '' },
  } as const

  const reserved = new Set([
    'local',
    ...'class function const var let return if else for while true false null export import void new this default switch case break continue try catch throw do extends static enum interface super'.split(
      ' ',
    ),
    ...Array.from(sdk.matchAll(/^export (?:const|class|function) (\w+)/gm), (m) => m[1]),
  ])
</script>

<script lang="ts">
  import { CodeXml } from 'lucide-svelte'
  import { tick } from 'svelte'
  import FileName from './FileName.svelte'
  import { identifierError } from './identifier'
  import type { Data, Editor } from './preset-editor'

  export let row: Data
  export let editor: Editor
  export let key: keyof typeof properties
  export let label: string

  $: ({ providers, files, usedFiles, events } = editor)
  $: direct = key === 'onClick' || key === 'notation'
  $: ({ type, prefix, empty } = properties[key])
  $: player = row.position === 'player'
  $: value = row[key]
  $: fn = (direct ? value : value?.fn) ?? ''
  $: owner = key === 'onClick' ? row.rule : value?.rule
  $: available = providers.filter(
    (p) =>
      !(p.fn in events) &&
      p.type === type &&
      (player ? /^\w+\s*:\s*Player$/.test(p.params) : !p.params) &&
      (key !== 'notation' || providers.filter((other) => other.fn === p.fn).length === 1),
  )
  $: matches = providers.filter((p) => p.fn === fn)
  $: current = owner
    ? matches.find((p) => p.id === owner)
    : matches.length === 1
      ? matches[0]
      : undefined
  $: selected = fn
    ? current && available.includes(current)
      ? current.id + '/' + fn
      : fn
    : value == null || direct
      ? ''
      : value.state
        ? ':state'
        : type === 'bool'
          ? String(!!value)
          : ':fixed'

  let dialog: HTMLDialogElement
  let nameInput: HTMLInputElement
  let name = ''
  let file = ''
  let destination = ''
  let creating = false
  $: taken = (value: string) =>
    value in events || reserved.has(value) || providers.some((p) => p.fn === value)
  $: error =
    identifierError(name, '関数名') ||
    (taken(name) ? 'この関数名は使用中です。別の関数名を入力してください。' : '') ||
    (!destination &&
      (identifierError(file, 'ファイル名') ||
        (usedFiles.includes(file)
          ? 'このファイル名は使用中です。追記する場合は作成先から選んでください。'
          : '')))

  function assign(fn: string, id: string, create = false) {
    if (key === 'onClick') {
      if (id) row.rule = id
      else delete row.rule
    }
    if (!fn) delete row[key]
    else row[key] = direct ? fn : { fn, rule: id }
    if (create) editor.createFunction(id, fn, type, player)
    editor.commit()
  }
  async function select(input: HTMLSelectElement) {
    const choice = input.value
    if (choice === ':fixed')
      return editor.set(row, key, type === 'i32[]' ? [0] : type === 'i32' ? 0 : '')
    if (choice === ':state')
      return editor.set(row, key, { state: 'fieldState', key: row.id ?? row.name ?? '' })
    if (choice === 'true' || choice === 'false') return editor.set(row, key, choice === 'true')
    if (choice !== ':new') {
      const [id, fn] = choice.split('/')
      assign(fn ?? '', id)
      return
    }
    input.value = selected
    const action = row.id ?? row.name ?? 'declaration'
    const stem = identifierError(action, 'ID') ? 'button' : action
    const base = (prefix + stem[0].toUpperCase() + stem.slice(1)).slice(0, 60)
    name = base
    for (let i = 2; taken(name); i++) name = base + i
    file = stem
    destination = files.includes(action) ? action : ''
    creating = true
    await tick()
    dialog.showModal()
    nameInput.select()
  }
</script>

<div class="property" role="group" aria-label={label}>
  <div class="picker">
    <label class="field">
      {label}
      <select
        value={selected}
        title={current ? fn + '（' + current.id + '.ts）' : undefined}
        on:change={(e) => select(e.currentTarget)}
      >
        {#if empty}<option value="">{empty}</option>{/if}
        {#if type === 'bool'}
          <option value="true">
            {key === 'required' ? '必須' : key === 'visible' ? '常に表示' : '常に有効'}
          </option>
          <option value="false">
            {key === 'required' ? '任意' : key === 'visible' ? '常に非表示' : '常に無効'}
          </option>
        {:else if !direct}
          <option value=":fixed">{key === 'options' ? '一覧から指定' : '固定値'}</option>
          {#if type === 'string'}<option value=":state">State</option>{/if}
        {/if}
        <option value=":new">新規作成...</option>
        {#if fn && selected === fn}
          <option value={fn} disabled>{fn}（定義を確認）</option>
        {/if}
        {#each available as item}
          <option value={item.id + '/' + item.fn}>{item.fn}（{item.id}.ts）</option>
        {/each}
      </select>
    </label>
    {#if current}
      <button
        class="icon"
        aria-label={fn + 'を編集'}
        title={fn + 'を編集'}
        on:click={() => editor.edit(current.id, current.offset)}
      >
        <CodeXml size={16} />
      </button>
    {/if}
  </div>
  {#if selected === ':fixed' && key !== 'options'}
    <label class="field">
      {key === 'label'
        ? row.type === 'button'
          ? 'ボタン名'
          : row.type === 'text'
            ? '見出し'
            : '欄のラベル'
        : key === 'value'
          ? '表示する文字列'
          : key === 'min'
            ? '最小値'
            : '最大値'}
      {#if type === 'i32'}
        <input
          type="number"
          {value}
          on:change={(e) =>
            editor.set(row, key, e.currentTarget.value === '' ? null : +e.currentTarget.value)}
        />
      {:else}
        <input {value} on:change={(e) => editor.set(row, key, e.currentTarget.value)} />
      {/if}
    </label>
  {:else if selected === ':state'}
    <label class="field">
      State<select
        value={value.state}
        on:change={(e) => editor.set(value, 'state', e.currentTarget.value)}
      >
        {#each ['gameState', 'turnState', 'fieldState', 'playerState'] as state}<option>
            {state}
          </option>{/each}
      </select>
    </label>
    <label class="field">
      キー<input
        value={value.key}
        on:change={(e) => editor.set(value, 'key', e.currentTarget.value)}
      />
    </label>
  {:else if fn && selected === fn}
    <small class="error">
      {fn} の提供元と型を確認してください。{player ? '(player: Player)' : '()'}: {type}
    </small>
  {:else if current && matches.length === 1 && key !== 'notation'}
    <label class="check pin">
      <input
        type="checkbox"
        checked={!!owner}
        on:change={(e) =>
          editor.set(
            key === 'onClick' ? row : value,
            'rule',
            e.currentTarget.checked ? current.id : null,
          )}
      />
      {current.id}.ts に固定
    </label>
  {:else if current}
    <small class="muted">{current.id}.ts</small>
  {/if}
</div>
{#if creating}
  <!-- A queued close event may arrive after the user reopens the dialog. -->
  <dialog
    closedby="any"
    on:close={(e) => {
      if (!e.currentTarget.open) creating = false
    }}
    bind:this={dialog}
    aria-label={label + 'を作成'}
  >
    <form
      class="stack"
      on:submit|preventDefault={() => {
        if (error) return
        dialog.close()
        assign(name, destination || file, true)
      }}
    >
      <h2>関数を作成</h2>
      <label class="field">
        関数名
        <input bind:this={nameInput} bind:value={name} spellcheck="false" autocapitalize="off" />
      </label>
      <label class="field">
        作成先
        <select bind:value={destination}>
          <option value="">新しいファイル</option>
          {#each files as id}<option value={id}>{id}.ts に追記</option>{/each}
        </select>
      </label>
      {#if !destination}<FileName bind:value={file} />{/if}
      <small class="muted">
        {name}({player ? 'player: Player' : ''}): {type} のひな形を作り、割り当てます。
      </small>
      {#if error}<small class="error" role="alert">{error}</small>{/if}
      <div class="row">
        <button class="primary" disabled={!!error}>作成して編集</button>
        <button type="button" on:click={() => dialog.close()}>キャンセル</button>
      </div>
    </form>
  </dialog>
{/if}

<style>
  .property {
    display: grid;
    gap: 8px;
    min-width: 0;
  }
  .pin {
    font-size: var(--sm);
  }
  .picker {
    min-width: 0;
    display: flex;
    gap: 4px;
    align-items: end;
  }
  .picker label {
    flex: 1;
  }
  .picker select {
    letter-spacing: 0;
  }
  dialog {
    width: 28rem;
  }
</style>
