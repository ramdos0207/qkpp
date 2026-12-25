<script lang="ts">
  import { parse, stringify, TomlError } from 'smol-toml'
  import { Undo2, Redo2 } from '@lucide/svelte'
  import { tick } from 'svelte'
  import CodeEditor from '../../editor/CodeEditor.svelte'
  import { offsetAt, type Issue } from '../../editor/diagnostics'
  import drawButton from './draw.as?raw'
  import { identifierError, controlError } from './identifier'
  import FileName from './FileName.svelte'
  import Identifier from './Identifier.svelte'
  import WorkbenchBasic from './WorkbenchBasic.svelte'
  import WorkbenchEvents from './WorkbenchEvents.svelte'
  import WorkbenchControls from './WorkbenchControls.svelte'
  import { renameFile, type Data, type Editor } from './preset-editor'
  import type { Project } from './types'

  interface Props {
    project: Project
    file: string
    invalidParams?: boolean
  }

  let {
    project = $bindable(),
    file = $bindable(),
    invalidParams = $bindable(false),
  }: Props = $props()

  function choose(id: string) {
    file = id
  }
  const events: Record<string, string> = {
    onStart: '開始時の配札',
    onTurnStart: '手番の開始',
    onPlay: '札を出したとき',
    onResolve: '操作後の処理と勝敗',
    onTimeup: '時間切れ',
    onLeave: '途中退出',
    onGameEnd: '終局と連戦',
    onView: '札の公開範囲',
  }
  const tabs = ['基本設定', 'イベント', 'ボタン・表示', 'コード']
  let tab = $state(0),
    event = $state('onPlay'),
    selection = $state(''),
    newFile = $state(''),
    error = $state(''),
    kind = $state('common')
  let sourceEditor = $state<CodeEditor>()!
  let buildIssues: Issue[] = $state([])

  let history: Project[] = $state([]),
    future: Project[] = $state([])
  let last = $state.snapshot(project)
  let lastKey = $state('')
  function observe(next: Project) {
    if (JSON.stringify(last) === JSON.stringify(next)) return
    buildIssues = []
    if (!lastKey || lastKey !== (file || 'toml') || !sourceEditor?.hasFocus()) {
      history = [...history.slice(-39), last]
    }
    lastKey = sourceEditor?.hasFocus() ? file || 'toml' : ''
    last = $state.snapshot(next)
    future = []
  }
  function undo(redo = false) {
    const next = (redo ? future : history).pop()
    if (!next) return
    buildIssues = []
    if (redo) history = [...history, last]
    else future = [...future, last]
    lastKey = ''
    last = $state.snapshot(next)
    project = next
    if (!Object.hasOwn(next.sources, file)) file = ''
    error = ''
  }
  function read(text: string): { data?: Data; issue?: string; location?: Issue } {
    try {
      const data = parse(text) as Data
      for (const k of ['rules', 'actions', 'displays', 'groups']) {
        if (
          data[k] !== undefined &&
          (!Array.isArray(data[k]) || data[k].some((r: any) => !r || typeof r.id !== 'string'))
        )
          throw Error(k + ' の配列とIDを確認してください。')
      }
      for (const k of ['deck', 'params', 'events', 'functions', 'bot', 'book']) {
        if (data[k] !== undefined && (typeof data[k] !== 'object' || Array.isArray(data[k])))
          throw Error(k + ' はテーブルで指定してください。')
      }
      function checkFields(fields: unknown, nested = false) {
        if (fields === undefined) return
        if (!Array.isArray(fields)) throw Error('入力欄の配列を確認してください。')
        for (const field of fields) {
          if (!field || typeof field !== 'object' || Array.isArray(field))
            throw Error('入力欄を確認してください。')
          if (!nested) checkFields(field.fields, true)
        }
      }
      for (const action of data.actions ?? []) checkFields(action.inputs)
      for (const group of data.groups ?? []) {
        for (const k of ['actions', 'displays'])
          if (group[k] !== undefined && !Array.isArray(group[k]))
            throw Error('グループの操作と表示はIDの配列で指定してください。')
      }
      data.rules ??= []
      data.actions ??= []
      data.displays ??= []
      data.params ??= {}
      data.events ??= {}
      data.functions ??= {}
      data.deck ??= {}
      if (Object.values(data.events).some((v) => !Array.isArray(v)))
        throw Error('イベントごとにファイル名（拡張子なし）の配列を指定してください。')
      return { data }
    } catch (e) {
      if (e instanceof TomlError) {
        const reason = e.message.split('\n')[0].replace(/^Invalid TOML document: /, '')
        const message = 'TOMLの書式を確認してください。' + reason
        return { issue: message, location: { line: e.line, column: e.column, message } }
      }
      return { issue: (e as Error).message }
    }
  }

  function commit() {
    if (!p) return
    project = { ...project, toml: stringify(p) }
    error = ''
  }
  function move(list: any[], i: number, to: number) {
    const [row] = list.splice(i, 1)
    if (to >= 0) list.splice(to, 0, row)
    commit()
  }
  function set(row: Data, k: string, value: any) {
    if (value == null) delete row[k]
    else row[k] = value
    commit()
  }
  async function edit(id: string, offset?: number) {
    file = id
    tab = 3
    await tick()
    sourceEditor?.focus(offset)
  }
  function openIssue(issue: Issue) {
    const id = issue.file ?? ''
    void edit(id, offsetAt(id ? project.sources[id] : project.toml, issue))
  }
  export function editToml() {
    if (parsed.location) openIssue(parsed.location)
    else void edit('')
  }
  export function report(issues: Issue[]) {
    buildIssues = issues
    openIssue(issues[0])
  }
  function rename(old: string, id: string) {
    if (!p) return
    renameFile(p, project.sources, old, id)
    if (file === old) file = id
    commit()
  }
  function remove(id: string, keepFile = false) {
    if (
      !p ||
      !confirm(
        id +
          (keepFile
            ? '.ts の登録を外しますか？ファイルは残ります。'
            : '.ts とその登録を削除しますか？'),
      )
    )
      return
    p.rules = p.rules.filter((r: Data) => r.id !== id)
    for (const list of Object.values(p.events) as string[][]) {
      for (let i = list.length - 1; i >= 0; i--) if (list[i] === id) list.splice(i, 1)
    }
    for (const k of Object.keys(p.functions)) if (p.functions[k] === id) delete p.functions[k]
    if (!keepFile) {
      delete project.sources[id]
      if (file === id) file = ''
    }
    commit()
  }
  function register(id: string) {
    if (!p || !id) return
    ;(p.events[event] ??= []).push(id)
    commit()
  }
  function check(id: string, used: string[], isFile = false) {
    const label = isFile ? 'ファイル名' : 'ID'
    error = isFile ? identifierError(id, label) : controlError(id, label)
    if (!error && used.includes(id))
      error = 'この' + label + 'は使用中です。別の' + label + 'を入力してください。'
    return !error
  }
  function create() {
    if (!p || !check(newFile, usedFiles, true)) return
    const target = kind === 'event' ? event : ''
    const src =
      kind === 'draw'
        ? drawButton
        : kind === 'cut'
          ? 'export function onPlay(): void {\n  const cards = action.cards\n  if (cards.length != 2 || cards[0].rank != 5 || cards[1].rank != 7) return\n  for (let i = 0; i < cards.length; i++) cards[i].move(field)\n  nextTurn(currentPlayer)\n  while (field.length > 0) field[0][0].move(discard)\n  return accept()\n}\n'
          : kind === 'common'
            ? 'export function MyFunction(): void {\n}\n'
            : 'export function ' +
              target +
              '(' +
              (target === 'onLeave' ? 'player: Player' : '') +
              '): void {\n  // ' +
              events[target] +
              '\n}\n'
    const id = newFile
    if (kind === 'draw') {
      if (
        !check(
          id,
          p.actions.map((a: Data) => a.id),
        )
      )
        return
      p.actions.push({
        id,
        type: 'button',
        label: '1枚引く',
        enabled: { fn: 'CanTake' },
        onClick: 'TakeOne',
      })
    }
    p.rules.push({
      id,
      rule: kind === 'cut' ? '57で場を流す' : kind === 'draw' ? '1枚引く' : id,
      version: 'v1',
    })
    if (kind === 'cut') (p.events.onPlay ??= []).unshift(id)
    else if (target) (p.events[target] ??= []).push(id)
    project.sources[id] = src
    newFile = ''
    commit()
    void edit(id)
  }
  function createFunction(id: string, fn: string, type: string, player: boolean) {
    if (!p) return
    if (!Object.hasOwn(project.sources, id)) p.rules.push({ id, rule: id, version: 'v1' })
    const existing = project.sources[id] ?? ''
    const start =
      existing +
      (existing ? '\n\n' : '') +
      'export function ' +
      fn +
      '(' +
      (player ? 'player: Player' : '') +
      '): ' +
      type +
      ' {\n  '
    const body: Record<string, string> = {
      void: '',
      bool: 'return true',
      string: 'return ""',
      i32: 'return 0',
      'i32[]': 'return [0, 1]',
    }
    project.sources[id] = start + body[type] + '\n}\n'
    void edit(id, start.length)
  }
  $effect(() => {
    observe(project)
  })
  const parsed = $derived(read(project.toml))
  const p = $derived(parsed.data)
  const placements = $derived((p?.rules ?? []) as { id: string; rule: string; version: string }[])
  const files = $derived(
    placements.map((rule) => rule.id).filter((id) => Object.hasOwn(project.sources, id)),
  )
  const usedFiles = $derived([
    ...Object.keys(project.sources),
    ...placements.map((rule) => rule.id),
  ])
  const unplaced = $derived(Object.keys(project.sources).filter((id) => !files.includes(id)))
  const providers = $derived(
    files.flatMap((id) =>
      Array.from(
        project.sources[id].matchAll(
          /\bexport\s+function\s+(\w+)\s*\(([^)]*)\)\s*(?::\s*(Array\s*<\s*i32\s*>|\w+(?:\[\])?))?/g,
        ),
        (m) => ({
          id,
          fn: m[1],
          params: m[2].trim(),
          type: m[3]?.startsWith('Array') && m[3].includes('<') ? 'i32[]' : (m[3] ?? 'void'),
          offset: m.index,
        }),
      ),
    ),
  )

  const editor: Editor = $derived({
    providers,
    events,
    files,
    usedFiles,
    edit,
    createFunction,
    commit,
    set,
    move,
  })
</script>

<div class="work page">
  <div class="toolbar">
    <div class="tabs" role="group" aria-label="編集する項目">
      {#each tabs as label, i}<button
          aria-pressed={tab === i}
          class:active={tab === i}
          onclick={() => {
            tab = i
            kind = i === 1 ? 'event' : 'common'
          }}
        >
          {label}
        </button>{/each}
    </div>
    <div class="row info">
      {#if p}
        <div class="row counts">
          <span>ルール <b>{placements.length}</b>件</span>
          <span>操作 <b>{p.actions.length}</b>件</span>
          <span>表示 <b>{p.displays.length}</b>件</span>
        </div>
      {/if}
      <div class="row history">
        <button
          class="icon"
          aria-label="編集を元に戻す"
          title="編集を元に戻す"
          disabled={!history.length}
          onclick={() => undo()}
        >
          <Undo2 size={18} />
        </button>
        <button
          class="icon"
          aria-label="編集をやり直す"
          title="編集をやり直す"
          disabled={!future.length}
          onclick={() => undo(true)}
        >
          <Redo2 size={18} />
        </button>
      </div>
    </div>
  </div>
  {#if parsed.issue && (!parsed.location || tab !== 3 || file)}
    <p class="error">{parsed.issue}</p>
    <button onclick={editToml}>TOMLを修正</button>
  {/if}
  {#if invalidParams && tab !== 0}
    <button class="link" onclick={() => (tab = 0)}>基本設定へ戻る</button>
  {/if}
  {#if p && (tab === 0 || invalidParams)}
    <WorkbenchBasic {p} inactive={tab !== 0} bind:invalidParams {set} {commit} />
  {/if}
  {#if p && tab === 1}
    <WorkbenchEvents
      {p}
      {events}
      bind:event
      {placements}
      {usedFiles}
      {unplaced}
      {providers}
      {set}
      {move}
      {edit}
      {register}
      {rename}
      {remove}
      {addRule}
    />
  {:else if p && tab === 2}
    <WorkbenchControls {p} bind:selection {editor} {set} {move} {commit} {check} />
  {/if}
  <div hidden={tab !== 3} class="source">
    <div class="row add">
      <label class="field">
        編集するファイル <select value={file} onchange={(e) => choose(e.currentTarget.value)}>
          <option value="">preset.toml</option>
          {#each Object.keys(project.sources) as id}<option value={id}>{id}.ts</option>{/each}
        </select>
      </label>
      {#if file && p}
        <Identifier
          label="ファイル名を変更"
          value={file}
          used={usedFiles}
          change={(v) => rename(file, v)}
        />
      {/if}
      {#if file}<button onclick={() => remove(file)}>ファイルを削除</button>{/if}
    </div>
    {#if file}
      {#each placements.filter((x) => x.id === file) as r}
        <div class="row add">
          <label class="field">
            ルール名 <input
              value={r.rule}
              onchange={(e) => set(r, 'rule', e.currentTarget.value)}
            />
          </label>
          <label class="field">
            版 <input
              value={r.version}
              onchange={(e) => set(r, 'version', e.currentTarget.value)}
            />
          </label>
        </div>
      {/each}
      <p class="muted">
        {Object.entries(p?.events ?? {})
          .filter(([, list]) => Array.isArray(list) && list.includes(file))
          .map(([k]) => k)
          .join(' ・ ') || 'イベントへの直接登録なし'}
      </p>
    {/if}
    {#key file}
      {#if file}
        <CodeEditor
          bind:this={sourceEditor}
          label="AssemblyScript"
          language="rule"
          {file}
          common={providers.filter((x) => x.id !== file && p?.functions[x.fn] === x.id)}
          issues={buildIssues}
          openFile={openIssue}
          onblur={() => (lastKey = '')}
          bind:value={project.sources[file]}
        />
      {:else}
        <CodeEditor
          bind:this={sourceEditor}
          label="プリセットのTOML"
          language="toml"
          issues={parsed.location ? [parsed.location] : buildIssues}
          openFile={openIssue}
          onblur={() => (lastKey = '')}
          bind:value={project.toml}
        />
      {/if}
    {/key}
    {#if !file}
      <small class="muted">
        画面の設定を変更すると TOML の書式が変わり、コメントは削除されます。
      </small>
    {/if}
  </div>
  {#if tab === 3}
    {@render addRule()}
  {/if}
  {#if error}<p role="alert" class="error">{error}</p>{/if}
</div>

{#snippet addRule()}
  <section class="stack panel">
    <h2>ルールを追加</h2>
    <form
      class="row add"
      onsubmit={(event) => {
        event.preventDefault()
        create()
      }}
    >
      <FileName bind:value={newFile} />
      <label class="field">
        ひな形<select bind:value={kind}>
          <option value="event">{events[event]}（{event}）</option>
          <option value="draw">1枚引くボタン</option><option value="cut">
            57で場を流す
          </option><option value="common"> 共通関数 </option>
        </select>
      </label>
      <button aria-label="ルールを追加">追加</button>
    </form>
  </section>
{/snippet}

<style>
  .work,
  .source {
    min-width: 0;
  }
  .work :is(input, select, label, button) {
    min-width: 0;
    max-width: 100%;
  }
  .toolbar {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px 16px;
  }
  .tabs {
    min-width: 0;
  }
  .history {
    flex-shrink: 0;
    margin-left: auto;
  }
  .info {
    flex: 1 1 auto;
    gap: 8px 16px;
  }
  .counts {
    min-height: 44px;
    font-size: var(--sm);
    color: var(--muted);
    gap: 4px 8px;
  }
  .counts b {
    font-size: var(--md);
    color: var(--text);
  }
  .add {
    align-items: end;
  }
  .add label {
    flex: 1 1 10rem;
  }
  .source p,
  .source .row + .row {
    margin-top: 12px;
    font-size: var(--sm);
  }
  .source :global(.code-editor) {
    margin-block: 12px;
  }
  @media (max-width: 767px) {
    .toolbar {
      gap: 8px;
    }
    .tabs {
      flex: 1 1 auto;
      gap: 4px;
    }
    .tabs button {
      flex: 1 1 auto;
      padding-inline: 8px;
    }
    .counts {
      min-height: 0;
      gap: 4px 8px;
      font-size: var(--xs);
    }
    .counts b {
      font-size: var(--sm);
    }
    .work {
      gap: 16px;
    }
    .info {
      gap: 8px;
    }
  }
</style>
