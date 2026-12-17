<script module lang="ts">
  import sdk from './sdk.as?raw'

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

  export let action: string
  export let key: string
  export let label: string
  export let fn = ''
  export let owner: string | undefined
  export let providers: { id: string; fn: string; type: string; offset: number }[]
  export let events: Record<string, string>
  export let files: string[]
  export let usedFiles: string[]
  export let edit: (id: string, offset: number) => void
  export let choose: (fn: string, id: string, create?: boolean) => void

  $: command = key === 'onClick'
  $: available = providers.filter(
    (p) => !(p.fn in events) && p.type === (command ? 'void' : 'bool'),
  )
  $: matches = providers.filter((p) => p.fn === fn && (!owner || p.id === owner))
  $: current = matches.length === 1 ? matches[0] : undefined
  $: selected = current && available.includes(current) ? current.id + '/' + fn : fn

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

  async function select(input: HTMLSelectElement) {
    if (input.value !== ':new') {
      const [id, fn] = input.value.split('/')
      choose(fn ?? '', id)
      return
    }
    input.value = selected
    const prefix = command ? 'On' : key === 'enabled' ? 'Can' : 'Show'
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

<div class="picker">
  <label class="field">
    {label}
    <select value={selected} on:change={(e) => select(e.currentTarget)}>
      <option value="">{command ? '選択してください' : '常に'}</option>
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
      on:click={() => current && edit(current.id, current.offset)}
    >
      <CodeXml size={16} />
    </button>
  {/if}
</div>
{#if creating}
  <!-- A queued close event may arrive after the user reopens the dialog. -->
  <dialog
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
        choose(name, destination || file, true)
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
        {command
          ? 'ボタンを押したときに実行する処理'
          : '条件を満たすときに true を返す処理'}のひな形を作り、ボタンに割り当てます。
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
  .picker {
    display: flex;
    gap: 4px;
    align-items: end;
  }
  .picker label {
    flex: 1;
  }
  dialog {
    width: 28rem;
  }
</style>
