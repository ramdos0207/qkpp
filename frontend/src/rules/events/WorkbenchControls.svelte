<script lang="ts">
  import { tick } from 'svelte'
  import FunctionPicker from './FunctionPicker.svelte'
  import Identifier from './Identifier.svelte'
  import ActionInputs from './ActionInputs.svelte'
  import GroupMembers from './GroupMembers.svelte'
  import type { Data, Editor } from './preset-editor'

  interface Props {
    p: Data
    selection?: string
    editor: Editor
    set: (row: Data, key: string, value: unknown) => void
    move: (list: unknown[], i: number, to: number) => void
    commit: () => void
    check: (id: string, used: string[], file?: boolean) => boolean
  }

  let {
    p = $bindable(),
    selection = $bindable(''),
    editor,
    set,
    move,
    commit,
    check,
  }: Props = $props()

  const positions: Record<string, string> = {
    game: 'ゲーム',
    field: '場',
    player: 'プレイヤー',
    hand: '手札',
    actions: '操作',
  }
  const controlGroups = [
    { key: 'actions', label: '手番の操作', noun: '操作', button: 'ボタン' },
    { key: 'displays', label: '状態の表示', noun: '表示', button: '状態表示' },
    { key: 'groups', label: 'グループ', noun: 'グループ', button: 'グループ' },
  ] as const
  type ControlKey = (typeof controlGroups)[number]['key']

  let newIds = $state({ actions: '', displays: '', groups: '' })
  let list = $state<HTMLElement>()!
  let detail = $state<HTMLElement>()!

  // Use the ID so the same item stays selected across moves and TOML reparses.
  const controls = $derived(
    controlGroups.flatMap(({ key }) =>
      ((p[key] ?? []) as Data[]).map((item, index) => ({
        key,
        item,
        index,
        id: key + '/' + item.id,
        title: typeof item.label === 'string' ? item.label : item.id,
        hint:
          key === 'displays'
            ? (positions[item.position] ?? item.position)
            : key === 'groups'
              ? (item.visible?.fn ?? '')
              : item.id === 'play'
                ? 'onPlay'
                : item.onClick,
      })),
    ),
  )
  const selected = $derived(controls.find((entry) => entry.id === selection) ?? controls[0])

  async function showDetail() {
    await tick()
    if (!detail) return
    const top = detail.getBoundingClientRect().top
    if (top < 0 || top > window.innerHeight - 160) {
      detail.focus({ preventScroll: true })
      detail.scrollIntoView({ block: 'start' })
    }
  }
  function backToList() {
    const active = list?.querySelector<HTMLButtonElement>('button[aria-pressed="true"]')
    active?.focus({ preventScroll: true })
    active?.scrollIntoView({ block: 'center' })
  }

  function addControl(key: ControlKey) {
    const id = newIds[key]
    const items = p[key] ?? []
    if (
      !check(
        id,
        items.map((a: Data) => a.id),
      )
    )
      return
    if (key === 'actions') items.push({ id, label: id, type: 'button' })
    else if (key === 'displays')
      items.push({
        id,
        label: id,
        type: 'text',
        position: 'field',
        value: { state: 'fieldState', key: id },
      })
    else items.push({ id, actions: [], displays: [] })
    p[key] = items
    selection = key + '/' + id
    newIds[key] = ''
    commit()
    void showDetail()
  }
  function renameControl(id: string) {
    if (!selected) return
    const { key, item } = selected
    if (key !== 'groups') {
      for (const group of p.groups ?? [])
        if (group[key]) group[key] = group[key].map((v: string) => (v === item.id ? id : v))
    }
    if (key === 'actions' && id === 'play') {
      delete item.onClick
      delete item.rule
    }
    item.id = id
    selection = key + '/' + id
    commit()
  }
  function reorderControl(by: number) {
    if (!selected) return
    selection = selected.id
    move(p[selected.key], selected.index, selected.index + by)
  }
  function removeControl(k: string, i: number) {
    const id = p[k][i].id
    for (const g of p.groups ?? [])
      if (k !== 'groups' && Array.isArray(g[k])) g[k] = g[k].filter((x: string) => x !== id)
    const adjacent = p[k][i + 1] ?? p[k][i - 1]
    selection = adjacent ? k + '/' + adjacent.id : ''
    move(p[k], i, -1)
  }
</script>

<div class="split">
  <div class="page" bind:this={list}>
    {#each controlGroups as group}
      <section class="stack">
        <h2>{group.label}</h2>
        <div class="choices">
          {#each controls.filter((entry) => entry.key === group.key) as entry}
            {@const hint = entry.hint ?? entry.item.id}
            <button
              aria-pressed={selected.id === entry.id}
              onclick={() => {
                selection = entry.id
                void showDetail()
              }}
            >
              {entry.title}
              {#if hint && hint !== entry.title}<small>{hint}</small>{/if}
            </button>
          {/each}
        </div>
        <div class="row add">
          <label class="field">
            ID<input aria-label={group.noun + 'ID'} bind:value={newIds[group.key]} />
          </label>
          <button aria-label={group.button + 'を追加'} onclick={() => addControl(group.key)}>
            追加
          </button>
        </div>
      </section>
    {/each}
  </div>
  <section class="stack detail" tabindex="-1" bind:this={detail}>
    {#if selected}
      {@const i = selected.index}
      {@const item = selected.item}
      <div class="row">
        <h2>{selected.title}</h2>
        {#if selected.title !== item.id}<span class="tag">{item.id}</span>{/if}
        <button class="link back" onclick={backToList}>一覧へ</button>
      </div>
      {#if selected.key !== 'actions' || item.id !== 'play'}
        <Identifier
          label="IDを変更"
          kind="control"
          value={item.id}
          used={p[selected.key].map((x: Data) => x.id)}
          change={renameControl}
        />
      {/if}
      {#if selected.key === 'actions'}
        <div class="grid">
          <FunctionPicker {editor} row={item} key="label" label="ラベル" />
          <label class="field">
            1手番の回数制限<input
              type="number"
              placeholder="制限なし"
              min="0"
              value={item.perTurn ?? ''}
              onchange={(e) =>
                set(item, 'perTurn', e.currentTarget.value === '' ? null : +e.currentTarget.value)}
            />
          </label>
          {#if item.id !== 'play'}
            <FunctionPicker {editor} row={item} key="onClick" label="押したときの関数" />
          {/if}
          <FunctionPicker {editor} row={item} key="visible" label="表示条件" />
          <FunctionPicker {editor} row={item} key="enabled" label="押せる条件" />
          <FunctionPicker {editor} row={item} key="notation" label="数譜の関数" />
          <label class="check">
            <input
              type="checkbox"
              checked={!!item.joinNext}
              onchange={(e) => set(item, 'joinNext', e.currentTarget.checked)}
            />
            次の操作と数譜をまとめる
          </label>
        </div>
        {#key item.id}<ActionInputs action={item} {editor} />{/key}
      {:else if selected.key === 'displays'}
        <div class="grid">
          <label class="field">
            表示位置<select
              value={item.position}
              onchange={(e) => set(item, 'position', e.currentTarget.value)}
            >
              {#each Object.entries(positions) as [k, l]}<option value={k}>{l}</option>{/each}
            </select>
          </label>
          <FunctionPicker {editor} row={item} key="visible" label="表示条件" />
          <FunctionPicker {editor} row={item} key="label" label="ラベル" />
          <FunctionPicker {editor} row={item} key="value" label="表示する値" />
        </div>
      {:else}
        <FunctionPicker {editor} row={item} key="visible" label="表示条件" />
        <GroupMembers {editor} group={item} preset={p} />
      {/if}
      <div class="row reorder">
        <button disabled={!i} onclick={() => reorderControl(-1)}>上へ</button>
        <button disabled={i === p[selected.key].length - 1} onclick={() => reorderControl(1)}>
          下へ
        </button>
        {#if selected.key !== 'actions' || item.id !== 'play'}
          <button onclick={() => removeControl(selected.key, i)}>
            {selected.key === 'actions'
              ? 'ボタンを削除'
              : selected.key === 'displays'
                ? '表示を削除'
                : 'グループを削除'}
          </button>
        {/if}
      </div>
    {:else}
      <p class="muted">IDを入力して項目を追加してください。</p>
    {/if}
  </section>
</div>

<style>
  .split {
    display: flex;
    flex-wrap: wrap;
    gap: 24px;
    align-items: flex-start;
  }
  .split > :first-child {
    flex: 1 1 14rem;
  }
  .back {
    display: none;
  }
  .detail {
    flex: 2 1 22rem;
    scroll-margin-top: 16px;
  }
  .choices {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(12rem, 100%), 1fr));
    gap: 4px;
  }
  .choices button {
    text-align: start;
    justify-content: space-between;
    border-color: transparent;
    background: var(--surface);
    padding: 8px 12px;
  }
  .choices small {
    display: block;
    font-weight: 400;
    color: var(--muted);
    letter-spacing: 0;
  }
  .choices button[aria-pressed='true'] {
    border-color: var(--accent);
    color: var(--accent);
    background: var(--subtle);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(12rem, 100%), 1fr));
    gap: 12px 16px;
    align-items: start;
  }
  .reorder {
    padding-top: 16px;
    border-top: 2px solid var(--line);
  }
  .add {
    align-items: end;
  }
  .add label {
    flex: 1 1 7rem;
  }
  @media (max-width: 767px) {
    .back {
      display: inline-flex;
      margin-left: auto;
    }
  }
</style>
