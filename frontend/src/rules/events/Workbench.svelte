<script lang="ts">
  import { parse, stringify } from 'smol-toml'
  import { Undo2, Redo2 } from 'lucide-svelte'
  import { tick } from 'svelte'
  import drawButton from './draw.as?raw'
  import exampleBot from '../../../../rules/bots/example.ts?raw'
  import botSdk from '../../../../rules/bots/sdk.ts?raw'
  import { identifierError, controlError } from './identifier'
  import FileName from './FileName.svelte'
  import Parameters from './Parameters.svelte'
  import RuleOrder from './RuleOrder.svelte'
  import FunctionPicker from './FunctionPicker.svelte'
  import PresetDeck from './PresetDeck.svelte'
  import Penalty from '../Penalty.svelte'
  import NumberKinds, { knownKinds } from '../NumberKinds.svelte'
  import EntryButtons from './EntryButtons.svelte'
  import Identifier from './Identifier.svelte'
  import ActionInputs from './ActionInputs.svelte'
  import GroupMembers from './GroupMembers.svelte'
  import { renameFile, type Data, type Editor } from './preset-editor'
  import type { Project } from './types'
  export let project: Project
  export let file: string
  export let invalidParams = false
  function choose(id: string) {
    file = id
  }
  const events: Record<string, string> = {
    onStart: '開始時の配札',
    onTurnStart: '手番の開始',
    onPlay: '札を出したとき',
    onResolve: '操作後の処理と勝敗',
    onTimeup: '時間切れ',
    OnLeave: '途中退出',
    onGameEnd: '終局と連戦',
    onView: '札の公開範囲',
  }
  const labels: Record<string, string> = {
    handSize: '配札枚数',
    penalty: '誤宣言で引く枚数',
    kind: '出せる数',
    base: '進数',
    cutNumber: 'グロタンカットの数',
    revolutionNumber: '革命の数',
    refill: '山札の補充',
    openHands: '手札を全員に公開',
  }
  const play = ['handSize', 'refill', 'penalty', 'openHands']
  const judging = ['base', 'kind', 'cutNumber', 'revolutionNumber']
  const positions: Record<string, string> = {
    game: 'ゲーム',
    field: '場',
    player: 'プレイヤー',
    hand: '手札',
    actions: '操作',
  }
  const tabs = ['基本設定', 'イベント', 'ボタン・表示', 'コード']
  let tab = 0,
    event = 'onPlay',
    newFile = '',
    error = '',
    kind = 'common'
  let newIds = { actions: '', displays: '', groups: '' }
  let code: HTMLTextAreaElement
  let detail: HTMLElement
  let list: HTMLElement
  function backToList() {
    const active = list.querySelector<HTMLButtonElement>('button[aria-pressed="true"]')
    active?.focus({ preventScroll: true })
    active?.scrollIntoView({ block: 'center' })
  }
  let selection = ''
  const controlGroups = [
    { key: 'actions', label: '手番の操作', noun: '操作', button: 'ボタン' },
    { key: 'displays', label: '状態の表示', noun: '表示', button: '状態表示' },
    { key: 'groups', label: 'グループ', noun: 'グループ', button: 'グループ' },
  ] as const
  type ControlKey = (typeof controlGroups)[number]['key']
  // Use the ID so the same item stays selected across moves and TOML reparses.
  $: controls = controlGroups.flatMap(({ key }) =>
    ((p?.[key] ?? []) as Data[]).map((item, index) => ({
      key,
      item,
      index,
      id: key + '/' + item.id,
      title: typeof item.label === 'string' ? item.label : item.id,
      hint:
        key === 'displays'
          ? (positions[item.position] ?? item.position)
          : key === 'groups'
            ? (item.visible?.fn ?? 'グループ')
            : item.id === 'play'
              ? 'onPlay'
              : item.onClick,
    })),
  )
  $: selected = controls.find((entry) => entry.id === selection) ?? controls[0]
  async function showDetail() {
    await tick()
    if (!detail) return
    const top = detail.getBoundingClientRect().top
    if (top < 0 || top > window.innerHeight - 160) {
      detail.focus({ preventScroll: true })
      detail.scrollIntoView({ block: 'start' })
    }
  }
  let history: Project[] = [],
    future: Project[] = []
  let last = structuredClone(project)
  let lastKey = ''
  function observe(p: Project) {
    if (JSON.stringify(last) === JSON.stringify(p)) return
    if (!lastKey || lastKey !== (file || 'toml') || document.activeElement !== code) {
      history = [...history.slice(-39), last]
    }
    lastKey = document.activeElement === code ? file || 'toml' : ''
    last = structuredClone(p)
    future = []
  }
  $: observe(project)
  function undo(redo = false) {
    const next = (redo ? future : history).pop()
    if (!next) return
    if (redo) history = [...history, last]
    else future = [...future, last]
    lastKey = ''
    last = structuredClone(next)
    project = next
    if (!Object.hasOwn(next.sources, file)) file = ''
    error = ''
  }
  function read(text: string): { data?: Data; issue?: string } {
    try {
      const p = parse(text) as Data
      for (const k of ['rules', 'actions', 'displays', 'groups']) {
        if (
          p[k] !== undefined &&
          (!Array.isArray(p[k]) || p[k].some((r: any) => !r || typeof r.id !== 'string'))
        )
          throw Error(k + ' の配列とIDを確認してください。')
      }
      for (const k of ['deck', 'params', 'events', 'functions', 'bot', 'book']) {
        if (p[k] !== undefined && (typeof p[k] !== 'object' || Array.isArray(p[k])))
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
      for (const action of p.actions ?? []) checkFields(action.inputs)
      for (const group of p.groups ?? []) {
        for (const k of ['actions', 'displays'])
          if (group[k] !== undefined && !Array.isArray(group[k]))
            throw Error('グループの操作と表示はIDの配列で指定してください。')
      }
      p.rules ??= []
      p.actions ??= []
      p.displays ??= []
      p.params ??= {}
      p.events ??= {}
      p.functions ??= {}
      p.deck ??= {}
      if (Object.values(p.events).some((v) => !Array.isArray(v)))
        throw Error('イベントごとにファイル名（拡張子なし）の配列を指定してください。')
      return { data: p }
    } catch (e) {
      return { issue: (e as Error).message }
    }
  }
  $: parsed = read(project.toml)
  $: p = parsed.data
  const groups = [
    { title: '配札と進行', keys: play },
    { title: '数の判定', keys: judging },
  ]
  $: order = (p?.events[event] ?? []) as string[]
  $: placements = (p?.rules ?? []) as { id: string; rule: string; version: string }[]
  $: files = placements.map((rule) => rule.id).filter((id) => Object.hasOwn(project.sources, id))
  $: usedFiles = [...Object.keys(project.sources), ...placements.map((rule) => rule.id)]
  $: unplaced = Object.keys(project.sources).filter((id) => !files.includes(id))
  $: providers = files.flatMap((id) =>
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
  )
  let editor: Editor
  $: editor = { providers, events, files, usedFiles, edit, createFunction, commit, set, move }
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
    code?.focus()
    if (code && offset !== undefined) {
      code.setSelectionRange(offset, offset)
      const line = code.value.slice(0, offset).split('\n').length
      code.scrollTop = (line - 3) * parseFloat(getComputedStyle(code).lineHeight)
    }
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
    if (p.bot?.source === id) delete p.bot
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
  function check(id: string, used: string[], file = false) {
    const label = file ? 'ファイル名' : 'ID'
    error = file ? identifierError(id, label) : controlError(id, label)
    if (!error && used.includes(id))
      error = 'この' + label + 'は使用中です。別の' + label + 'を入力してください。'
    return !error
  }
  function create() {
    if (!p || !check(newFile, usedFiles, true)) return
    if (kind === 'bot') {
      const id = newFile
      p.bot = { ...p.bot, source: id }
      project.sources[id] = exampleBot
      newFile = ''
      kind = 'common'
      commit()
      void edit(id)
      return
    }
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
              (target === 'OnLeave' ? 'player: Player' : '') +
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
      rule: kind === 'cut' ? '57で場流し' : kind === 'draw' ? '1枚引く' : id,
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
  function addControl(key: ControlKey) {
    if (!p) return
    const id = newIds[key]
    const list = p[key] ?? []
    if (
      !check(
        id,
        list.map((a: Data) => a.id),
      )
    )
      return
    if (key === 'actions') list.push({ id, label: id, type: 'button' })
    else if (key === 'displays')
      list.push({
        id,
        label: id,
        type: 'text',
        position: 'field',
        value: { state: 'fieldState', key: id },
      })
    else list.push({ id, actions: [], displays: [] })
    p[key] = list
    selection = key + '/' + id
    newIds[key] = ''
    commit()
    void showDetail()
  }
  function renameControl(id: string) {
    if (!p || !selected) return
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
    if (!p || !selected) return
    selection = selected.id
    move(p[selected.key], selected.index, selected.index + by)
  }
  function removeControl(k: string, i: number) {
    if (!p) return
    const id = p[k][i].id
    for (const g of p.groups ?? [])
      if (k !== 'groups' && Array.isArray(g[k])) g[k] = g[k].filter((x: string) => x !== id)
    const adjacent = p[k][i + 1] ?? p[k][i - 1]
    selection = adjacent ? k + '/' + adjacent.id : ''
    move(p[k], i, -1)
  }
  function indent(e: KeyboardEvent) {
    if (e.key !== 'Tab' || e.shiftKey || e.altKey || e.ctrlKey || e.metaKey) return
    e.preventDefault()
    code.setRangeText('  ', code.selectionStart, code.selectionEnd, 'end')
    code.dispatchEvent(new Event('input'))
  }
</script>

<div class="work page">
  <div class="toolbar">
    <div class="tabs" role="group" aria-label="編集する項目">
      {#each tabs as label, i}<button
          aria-pressed={tab === i}
          class:active={tab === i}
          on:click={() => {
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
          on:click={() => undo()}
        >
          <Undo2 size={18} />
        </button>
        <button
          class="icon"
          aria-label="編集をやり直す"
          title="編集をやり直す"
          disabled={!future.length}
          on:click={() => undo(true)}
        >
          <Redo2 size={18} />
        </button>
      </div>
    </div>
  </div>
  {#if parsed.issue}<p class="error">TOMLを確認してください。{parsed.issue}</p>
    <button on:click={() => edit('')}>TOMLを修正</button>{/if}
  {#if invalidParams && tab !== 0}
    <button class="link" on:click={() => (tab = 0)}> 「基本設定」に戻ってキーを確認する </button>
  {/if}
  {#if p && (tab === 0 || invalidParams)}
    <div class="columns" class:inactive={tab !== 0}>
      <div class="page">
        <label class="field name">
          ゲーム名<input
            value={p.name ?? ''}
            maxlength="80"
            on:change={(e) => set(p!, 'name', e.currentTarget.value)}
          />
        </label>
        {#each groups as group}
          {@const keys = group.keys.filter((k) =>
            ['string', 'number', 'boolean'].includes(typeof p!.params[k]),
          )}
          {#if keys.length}
            <section class="stack group">
              <h2>{group.title}</h2>
              <div class="grid">
                {#each keys as k}
                  {@const v = p.params[k]}
                  {#if typeof v === 'boolean'}
                    <label class="check">
                      <input
                        type="checkbox"
                        checked={v}
                        on:change={(e) => set(p!.params, k, e.currentTarget.checked)}
                      />
                      {labels[k] ?? k}
                    </label>
                  {:else if k === 'penalty' && typeof v === 'number' && v >= -1}
                    <div class="penalty">
                      <Penalty value={v} change={(n) => set(p!.params, k, n)} />
                    </div>
                  {:else if k === 'kind' && typeof v === 'string' && knownKinds(v)}
                    <div class="kinds">
                      <NumberKinds
                        selected={v.split(',')}
                        change={(values) => set(p!.params, k, values.join(','))}
                      />
                    </div>
                  {:else}
                    <label class="field">
                      {labels[k] ?? k}
                      {#if k === 'refill' && ['fifo', 'shuffle', 'none'].includes(v)}
                        <select
                          value={v}
                          on:change={(e) => set(p!.params, k, e.currentTarget.value)}
                        >
                          <option value="fifo">古い順</option><option value="shuffle">
                            シャッフル
                          </option><option value="none">補充しない</option>
                        </select>
                      {:else if typeof v === 'number'}
                        <input
                          type="number"
                          value={v}
                          on:change={(e) => set(p!.params, k, e.currentTarget.valueAsNumber)}
                        />
                      {:else}
                        <input
                          value={v}
                          on:change={(e) => set(p!.params, k, e.currentTarget.value)}
                        />
                      {/if}
                    </label>
                  {/if}
                {/each}
              </div>
            </section>
          {/if}
        {/each}
        <Parameters
          params={p.params}
          {labels}
          change={(values) => set(p!, 'params', values)}
          bind:invalid={invalidParams}
        />
        <section class="stack group">
          <h2>図鑑とbot</h2>
          <label class="check">
            <input
              type="checkbox"
              checked={p.book?.type === 'decimal'}
              on:change={(e) =>
                set(p!, 'book', e.currentTarget.checked ? { type: 'decimal' } : null)}
            />
            十進数の出し札を図鑑に自己申告する
          </label>
          <div class="grid">
            <label class="field">
              botの戦略<select
                value={p.bot?.source ?? ''}
                on:change={(e) =>
                  set(
                    p!,
                    'bot',
                    e.currentTarget.value ? { ...p!.bot, source: e.currentTarget.value } : null,
                  )}
              >
                <option value="">同梱しない</option>
                {#each unplaced as id}<option value={id}>{id}.ts</option>{/each}
              </select>
            </label>
            {#if p.bot?.source}
              <label class="field">
                botの仮配札で復元する情報<select
                  value={p.bot.simulation ?? ''}
                  on:change={(e) => set(p!.bot, 'simulation', e.currentTarget.value || null)}
                >
                  <option value="">指定なし</option>
                  <option value="numbers">素数大富豪</option>
                  <option value="classic">普通の大富豪</option>
                </select>
              </label>
              <Identifier
                label="戦略のファイル名"
                value={p.bot.source}
                used={usedFiles}
                change={(v) => rename(p!.bot.source, v)}
              />
            {/if}
          </div>
          <small class="muted">
            「ファイル」で戦略を読み込むか、「イベント」の「ルールを追加」でひな形「botの戦略」を選べます。
          </small>
        </section>
      </div>
      <PresetDeck deck={p.deck} {commit} />
    </div>
  {/if}
  {#if p && tab === 1}
    <div class="split">
      <section class="stack" bind:this={list}>
        <h2>実行のタイミング</h2>
        <div class="choices">
          {#each Object.entries(events) as [id, label]}
            <button
              aria-pressed={event === id}
              on:click={() => {
                event = id
                void showDetail()
              }}
            >
              <span>{label}<small>{id}</small></span>
              <span class="num">{p.events[id]?.length ?? 0}</span>
            </button>
          {/each}
        </div>
      </section>
      <section class="stack detail" tabindex="-1" bind:this={detail}>
        <div class="row">
          <h2>ルールの実行順</h2>
          <span class="tag">{events[event]}</span>
          <button class="link back" on:click={backToList}>一覧へ</button>
        </div>
        <small class="muted">
          {event === 'onPlay'
            ? '上から順に判定し、accept または reject で打ち切ります。return だけなら次に進みます。'
            : '上から順に実行します。'}
        </small>
        {#key event}
          <RuleOrder {order} rules={placements} move={(from, to) => move(order, from, to)} {edit} />
        {/key}
        <div class="row register">
          {#each providers.filter((x) => x.fn === event) as x}<button
              disabled={order.length >= 32}
              on:click={() => register(x.id)}
            >
              ＋ {x.id}.ts を{order.includes(x.id) ? '再度登録' : '登録'}
            </button>{/each}
        </div>
        {@render addRule()}
      </section>
    </div>
    <details>
      <summary>ルールの配置（{placements.length}件）</summary>
      {#each placements as r, i}
        <div class="row add step">
          <Identifier
            label="ルールID"
            value={r.id}
            used={usedFiles}
            change={(v) => rename(r.id, v)}
          />
          {@render ruleInfo(r)}
          <EntryButtons
            label={r.id + 'の配置'}
            index={i}
            count={placements.length}
            move={(to) => (to < 0 ? remove(r.id, true) : move(placements, i, to))}
          />
        </div>
      {/each}
      <div class="row register">
        {#each unplaced.filter((id) => id !== p!.bot?.source) as id}
          <button
            on:click={() => set(p!, 'rules', [...placements, { id, rule: id, version: 'v1' }])}
          >
            ＋ {id}.ts を配置
          </button>
        {/each}
      </div>
    </details>
    <section class="stack">
      <h2>共通関数の提供元</h2>
      <div class="bindings">
        {#each Object.entries(p.functions) as [fn, id]}
          <div class="spread step">
            <label class="field">
              {fn}
              <select
                value={String(id)}
                on:change={(e) => set(p!.functions, fn, e.currentTarget.value)}
              >
                {#each providers.filter((x) => x.fn === fn) as x}<option value={x.id}>
                    {x.id}.ts
                  </option>{/each}
              </select>
            </label>
            <button on:click={() => set(p!.functions, fn, null)}>外す</button>
          </div>
        {/each}
      </div>
      <div class="row register">
        {#each providers.filter((x) => !(x.fn in events) && !p!.functions[x.fn]) as x}<button
            on:click={() => set(p!.functions, x.fn, x.id)}
          >
            ＋ {x.fn}（{x.id}.ts）
          </button>{/each}
      </div>
    </section>
  {:else if p && tab === 2}
    <div class="split">
      <div class="page" bind:this={list}>
        {#each controlGroups as group}
          <section class="stack">
            <h2>{group.label}</h2>
            <div class="choices">
              {#each controls.filter((entry) => entry.key === group.key) as entry}
                <button
                  aria-pressed={selected.id === entry.id}
                  on:click={() => {
                    selection = entry.id
                    void showDetail()
                  }}
                >
                  {entry.title}
                  <small>{entry.hint ?? entry.item.id}</small>
                </button>
              {/each}
            </div>
            <div class="row add">
              <label class="field">{group.noun}ID<input bind:value={newIds[group.key]} /></label>
              <button on:click={() => addControl(group.key)}>{group.button}を追加</button>
            </div>
          </section>
        {/each}
      </div>
      <section class="stack detail" tabindex="-1" bind:this={detail}>
        {#if selected}
          {@const i = selected.index}
          <div class="row">
            <h2>{selected.title}</h2>
            <span class="tag">{selected.item.id}</span>
            <button class="link back" on:click={backToList}>一覧へ</button>
          </div>
          {@const item = selected.item}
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
              <FunctionPicker {editor} row={item} key="label" label="ラベルの指定" />
              <label class="field">
                1手番の回数制限<input
                  type="number"
                  placeholder="制限なし"
                  min="0"
                  value={item.perTurn ?? ''}
                  on:change={(e) =>
                    set(
                      item,
                      'perTurn',
                      e.currentTarget.value === '' ? null : +e.currentTarget.value,
                    )}
                />
              </label>
              {#if item.id !== 'play'}
                <FunctionPicker {editor} row={item} key="onClick" label="押したときの関数" />
              {/if}
              <FunctionPicker {editor} row={item} key="visible" label="表示条件の関数" />
              <FunctionPicker {editor} row={item} key="enabled" label="押せる条件の関数" />
              <FunctionPicker {editor} row={item} key="notation" label="数譜の関数" />
              <label class="check">
                <input
                  type="checkbox"
                  checked={!!item.joinNext}
                  on:change={(e) => set(item, 'joinNext', e.currentTarget.checked)}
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
                  on:change={(e) => set(item, 'position', e.currentTarget.value)}
                >
                  {#each Object.entries(positions) as [k, l]}<option value={k}>{l}</option>{/each}
                </select>
              </label>
              <FunctionPicker {editor} row={item} key="visible" label="表示条件の関数" />
              <FunctionPicker {editor} row={item} key="label" label="ラベルの指定" />
              <FunctionPicker {editor} row={item} key="value" label="表示する値" />
            </div>
          {:else}
            <FunctionPicker {editor} row={item} key="visible" label="グループの表示条件" />
            <GroupMembers {editor} group={item} preset={p} />
          {/if}
          <div class="row reorder">
            <button disabled={!i} on:click={() => reorderControl(-1)}>上へ</button>
            <button disabled={i === p[selected.key].length - 1} on:click={() => reorderControl(1)}>
              下へ
            </button>
            {#if selected.key !== 'actions' || selected.item.id !== 'play'}
              <button on:click={() => removeControl(selected.key, i)}>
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
  {/if}
  <div hidden={tab !== 3} class="source">
    <div class="row add">
      <label class="field">
        編集するファイル <select value={file} on:change={(e) => choose(e.currentTarget.value)}>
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
      {#if file}<button on:click={() => remove(file)}>ファイルを削除</button>{/if}
    </div>
    {#if file}
      {#each placements.filter((x) => x.id === file) as r}
        <div class="row add">
          {@render ruleInfo(r)}
        </div>
      {/each}
      {#if file === p?.bot?.source}
        <p class="muted">「自動選択」の席で使うbotの戦略です。自席に見える情報で手を選びます。</p>
        <details>
          <summary>botで使える関数</summary>
          <pre>{botSdk}</pre>
        </details>
      {:else}
        <p class="muted">
          {Object.entries(p?.events ?? {})
            .filter(([, list]) => Array.isArray(list) && list.includes(file))
            .map(([k]) => k)
            .join(' ・ ') || 'イベントへの直接登録なし'}
        </p>
      {/if}
    {/if}
    {#key file}
      {#if file}<textarea
          bind:this={code}
          aria-label="AssemblyScript"
          on:blur={() => (lastKey = '')}
          on:keydown={indent}
          spellcheck="false"
          bind:value={project.sources[file]}></textarea>
      {:else}<textarea
          bind:this={code}
          aria-label="プリセットのTOML"
          on:keydown={indent}
          spellcheck="false"
          bind:value={project.toml}></textarea>{/if}
    {/key}
    <small class="muted">
      Tab で字下げ、Shift + Tab で入力欄を離れます。画面の設定を変更すると TOML
      の書式が変わり、コメントは削除されます。
    </small>
  </div>
  {#if tab === 3}
    {@render addRule()}
  {/if}
  {#if error}<p role="alert" class="error">{error}</p>{/if}
</div>

{#snippet ruleInfo(r: Data)}
  <label class="field">
    ルール名 <input value={r.rule} on:change={(e) => set(r, 'rule', e.currentTarget.value)} />
  </label>
  <label class="field">
    版 <input value={r.version} on:change={(e) => set(r, 'version', e.currentTarget.value)} />
  </label>
{/snippet}

{#snippet addRule()}
  <section class="stack panel">
    <h2>ルールを追加</h2>
    <form class="row add" on:submit|preventDefault={create}>
      <FileName bind:value={newFile} />
      <label class="field">
        ひな形<select bind:value={kind}>
          <option value="event">{events[event]}（{event}）</option>
          <option value="draw">1枚引くボタン</option><option value="cut">
            57で場を流す
          </option><option value="common"> 共通関数 </option>
          <option value="bot">botの戦略</option>
        </select>
      </label>
      <button>ルールを追加</button>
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
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(12rem, 100%), 1fr));
    gap: 12px 16px;
    align-items: start;
  }
  .columns {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(20rem, 100%), 1fr));
    align-items: start;
    gap: 32px;
  }
  .name {
    font-size: var(--lg);
    line-height: 1.4;
    gap: 12px;
  }
  .group {
    gap: 12px;
  }
  .group + .group,
  .reorder {
    padding-top: 16px;
    border-top: 2px solid var(--line);
  }
  .group .grid {
    grid-template-columns: repeat(auto-fit, minmax(min(10rem, 100%), 1fr));
    align-items: end;
  }
  .penalty,
  .group .check,
  .kinds {
    grid-column: 1 / -1;
  }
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
  .bindings {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(15rem, 100%), 1fr));
    gap: 0 24px;
  }
  .bindings .step {
    align-items: end;
    gap: 8px;
  }
  .bindings label {
    flex: 1 1 9rem;
  }
  .step {
    padding: 12px 0;
    border-bottom: 2px solid var(--line);
    overflow-wrap: anywhere;
  }
  .columns.inactive {
    display: none;
  }
  .register:empty {
    display: none;
  }
  .add {
    align-items: end;
  }
  .add label {
    flex: 1 1 10rem;
  }
  .split > .page .add label {
    flex-basis: 7rem;
  }
  .source p,
  .source .row + .row {
    margin-top: 12px;
    font-size: var(--sm);
  }
  .source textarea {
    font-family: monospace;
    font-size: var(--sm);
    line-height: 1.6;
    letter-spacing: 0;
    width: 100%;
    height: clamp(16rem, 45vh, 40rem);
    tab-size: 2;
    margin: 12px 0;
    white-space: pre;
  }
  .source pre {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  @media (max-width: 767px) {
    .back {
      display: inline-flex;
      margin-left: auto;
    }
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
