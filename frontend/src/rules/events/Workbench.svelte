<script lang="ts">
  import { parse, stringify } from 'smol-toml'
  import { ArrowUp, ArrowDown, CodeXml, Undo2, Redo2 } from 'lucide-svelte'
  import { tick } from 'svelte'
  import PresetDeck from './PresetDeck.svelte'
  import Penalty from '../Penalty.svelte'
  import NumberKinds, { knownKinds } from '../NumberKinds.svelte'
  import type { Project } from './types'
  export let project: Project
  export let file: string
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
    refill: '山札の補充',
    openHands: '手札を全員に公開',
  }
  const play = ['handSize', 'refill', 'penalty', 'openHands']
  const judging = ['base', 'kind']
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
    kind = 'common',
    key = '',
    param = '',
    actionId = '',
    displayId = ''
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
    { key: 'actions', label: '手番の操作' },
    { key: 'displays', label: '状態の表示' },
  ] as const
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
  type Data = Record<string, any>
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
      for (const k of ['deck', 'params', 'events', 'functions']) {
        if (p[k] !== undefined && (typeof p[k] !== 'object' || Array.isArray(p[k])))
          throw Error(k + ' はテーブルで指定してください。')
      }
      if (
        p.actions?.some(
          (a: Data) =>
            a.inputs !== undefined &&
            (!Array.isArray(a.inputs) || a.inputs.some((v: unknown) => typeof v !== 'object')),
        )
      )
        throw Error('入力欄の配列を確認してください。')
      p.rules ??= []
      p.actions ??= []
      p.displays ??= []
      p.params ??= {}
      p.events ??= {}
      p.functions ??= {}
      p.deck ??= {}
      if (Object.values(p.events).some((v) => !Array.isArray(v)))
        throw Error('イベントごとに配置IDの配列を指定してください。')
      return { data: p }
    } catch (e) {
      return { issue: (e as Error).message }
    }
  }
  $: parsed = read(project.toml)
  $: p = parsed.data
  $: groups = [
    { title: '配札と進行', keys: play },
    { title: '数の判定', keys: judging },
    {
      title: 'その他の設定',
      keys: Object.keys(p?.params ?? {}).filter((k) => !Object.hasOwn(labels, k)),
    },
  ]
  $: order = (p?.events[event] ?? []) as string[]
  $: placements = (p?.rules ?? []) as { id: string; rule: string; version: string }[]
  $: providers = Object.keys(project.sources).flatMap((id) =>
    Array.from(project.sources[id].matchAll(/\bexport\s+function\s+(\w+)/g), (m) => ({
      id,
      fn: m[1],
    })),
  )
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
  async function edit(id: string) {
    file = id
    tab = 3
    await tick()
    code?.focus()
  }
  function remove(id: string) {
    if (!p || !confirm(id + '.ts とイベント・共通関数の登録を削除しますか？')) return
    p.rules = p.rules.filter((r: Data) => r.id !== id)
    for (const list of Object.values(p.events) as string[][]) {
      for (let i = list.length - 1; i >= 0; i--) if (list[i] === id) list.splice(i, 1)
    }
    for (const k of Object.keys(p.functions)) if (p.functions[k] === id) delete p.functions[k]
    delete project.sources[id]
    if (file === id) file = ''
    commit()
  }
  function register(id: string) {
    if (!p || !id) return
    ;(p.events[event] ??= []).push(id)
    commit()
  }
  function check(id: string, used: string[]) {
    error = ''
    if (!/^[A-Za-z_]\w{0,63}$/.test(id) || id in Object.prototype || used.includes(id)) {
      error = '未使用のIDを英字または下線で始まる半角英数字と下線で入力してください。'
      return false
    }
    return true
  }
  function create() {
    if (!p || !check(newFile, Object.keys(project.sources))) return
    const target = kind === 'event' ? event : ''
    const src =
      kind === 'draw'
        ? 'export function CanTake(): bool { return deck.length > 0 && turnState["drawn"] == "" }\n\nexport function TakeOne(): void {\n  deck[0].move(currentPlayer)\n  turnState["drawn"] = "1"\n}\n'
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
  function changeParam() {
    if (!p || !check(key, Object.keys(p.params))) return
    p.params[key] = /^-?\d+$/.test(param)
      ? Number(param)
      : param === 'true' || param === 'false'
        ? param === 'true'
        : param
    key = param = ''
    commit()
  }
  function addControl(isAction: boolean) {
    if (!p) return
    const list = isAction ? p.actions : p.displays
    const id = isAction ? actionId : displayId
    if (
      !check(
        id,
        list.map((a: Data) => a.id),
      )
    )
      return
    list.push(
      isAction
        ? { id, label: id, type: 'button', onClick: '' }
        : {
            id,
            label: id,
            type: 'text',
            position: 'field',
            value: { state: 'fieldState', key: id },
          },
    )
    selection = (isAction ? 'actions/' : 'displays/') + id
    void showDetail()
    if (isAction) actionId = ''
    else displayId = ''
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
      if (Array.isArray(g[k])) g[k] = g[k].filter((x: string) => x !== id)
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
  {#if p && tab === 0}
    <div class="columns">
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
        <section class="stack group">
          <h2>設定項目を追加</h2>
          <div class="row add">
            <label class="field">キー<input bind:value={key} /></label>
            <label class="field">初期値<input bind:value={param} /></label>
            <button on:click={changeParam}>項目を追加</button>
          </div>
          <small class="muted">
            整数と true、false 以外は文字列で保存します。ルールから params で読めます。
          </small>
        </section>
      </div>
      <PresetDeck deck={p.deck} {commit} />
    </div>
  {:else if p && tab === 1}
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
        <div>
          {#each order as id, i}
            <div class="spread step">
              <div class="row">
                <b class="num index">{i + 1}</b>
                <div>
                  <b>{placements.find((r) => r.id === id)?.rule ?? id}</b>
                  <div class="muted filename">{id}.ts</div>
                </div>
              </div>
              <div class="row moves">
                <button
                  class="icon"
                  aria-label={id + 'を上へ'}
                  disabled={!i}
                  on:click={() => move(order, i, i - 1)}
                >
                  <ArrowUp size={16} />
                </button>
                <button
                  class="icon"
                  aria-label={id + 'を下へ'}
                  disabled={i === order.length - 1}
                  on:click={() => move(order, i, i + 1)}
                >
                  <ArrowDown size={16} />
                </button>
                <button on:click={() => edit(id)}><CodeXml size={16} />編集</button>
                <button on:click={() => move(order, i, -1)}>外す</button>
              </div>
            </div>
          {:else}<p>このタイミングに登録したルールはありません。</p>{/each}
        </div>
        <div class="row register">
          {#each providers.filter((x) => x.fn === event && !order.includes(x.id)) as x}<button
              on:click={() => register(x.id)}
            >
              ＋ {x.id} を登録
            </button>{/each}
        </div>
        {@render addRule()}
      </section>
    </div>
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
            ＋ {x.fn}（{x.id}）
          </button>{/each}
      </div>
    </section>
  {:else if p && tab === 2}
    <datalist id="functions">
      {#each providers.filter((x) => !(x.fn in events)) as x}
        <option value={x.fn}>{x.id}.ts</option>
      {/each}
    </datalist>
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
              {#if group.key === 'actions'}
                <label class="field">操作ID<input bind:value={actionId} /></label>
                <button on:click={() => addControl(true)}>ボタンを追加</button>
              {:else}
                <label class="field">表示ID<input bind:value={displayId} /></label>
                <button on:click={() => addControl(false)}>状態表示を追加</button>
              {/if}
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
          {#if selected.key === 'actions'}
            {@const a = selected.item}
            <div class="grid">
              {#if typeof a.label === 'string'}<label class="field">
                  ボタン名<input
                    value={a.label}
                    on:change={(e) => set(a, 'label', e.currentTarget.value)}
                  />
                </label>{/if}
              {#if a.id !== 'play'}<label class="field">
                  押したときの関数<input
                    list="functions"
                    value={a.onClick}
                    on:change={(e) => set(a, 'onClick', e.currentTarget.value)}
                  />
                </label>{/if}
              <label class="field">
                1手番の回数制限<input
                  type="number"
                  placeholder="制限なし"
                  min="0"
                  value={a.perTurn ?? ''}
                  on:change={(e) =>
                    set(a, 'perTurn', e.currentTarget.value === '' ? null : +e.currentTarget.value)}
                />
              </label>
              {#each [['visible', '表示条件'], ['enabled', '押せる条件']] as [k, label]}
                <label class="field">
                  {label}の関数<input
                    list="functions"
                    placeholder="常に"
                    value={a[k]?.fn ?? ''}
                    on:change={(e) =>
                      set(a, k, e.currentTarget.value ? { fn: e.currentTarget.value } : null)}
                  />
                </label>
              {/each}
            </div>
            <h3>手番の入力欄</h3>
            {#each a.inputs ?? [] as f, j}
              <div class="spread step">
                <span>{f.label ?? f.name}（{f.type}）</span><button
                  on:click={() => move(a.inputs, j, -1)}
                >
                  入力欄を外す
                </button>
              </div>{/each}
            <div class="row">
              {#each [['cards', '札'], ['player', '相手'], ['integer', '整数'], ['checkbox', 'チェック']] as [type, label]}
                <button
                  disabled={a.inputs?.some((f: Data) => f.name === type)}
                  on:click={() => {
                    ;(a.inputs ??= []).push({ name: type, type, label })
                    commit()
                  }}
                >
                  ＋ {label}
                </button>
              {/each}
            </div>
          {:else}
            {@const d = selected.item}
            <div class="grid">
              <label class="field">
                表示位置<select
                  value={d.position}
                  on:change={(e) => set(d, 'position', e.currentTarget.value)}
                >
                  {#each Object.entries(positions) as [k, l]}<option value={k}>
                      {l}
                    </option>{/each}
                </select>
              </label>
              {#if typeof d.label === 'string'}<label class="field">
                  見出し<input
                    value={d.label}
                    on:change={(e) => set(d, 'label', e.currentTarget.value)}
                  />
                </label>{/if}
              {#if d.value?.state}<label class="field">
                  State<select
                    value={d.value.state}
                    on:change={(e) => set(d.value, 'state', e.currentTarget.value)}
                  >
                    {#each ['gameState', 'turnState', 'fieldState', 'playerState'] as name}<option>
                        {name}
                      </option>{/each}
                  </select>
                </label>
                <label class="field">
                  キー<input
                    value={d.value.key}
                    on:change={(e) => set(d.value, 'key', e.currentTarget.value)}
                  />
                </label>{/if}
            </div>
          {/if}
          <div class="row reorder">
            <button disabled={!i} on:click={() => reorderControl(-1)}>上へ</button>
            <button disabled={i === p[selected.key].length - 1} on:click={() => reorderControl(1)}>
              下へ
            </button>
            {#if selected.key === 'displays' || selected.item.id !== 'play'}
              <button on:click={() => removeControl(selected.key, i)}>
                {selected.key === 'actions' ? 'ボタンを削除' : '表示を削除'}
              </button>
            {/if}
          </div>
        {:else}
          <p class="muted">操作IDまたは表示IDを入力して項目を追加してください。</p>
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
      {#if file}<button on:click={() => remove(file)}>配置を削除</button>{/if}
    </div>
    {#if file}
      {#each placements.filter((x) => x.id === file) as r}
        <div class="row add">
          <label class="field">
            ルール名 <input
              value={r.rule}
              on:change={(e) => set(r, 'rule', e.currentTarget.value)}
            />
          </label>
          <label class="field">
            版 <input
              value={r.version}
              on:change={(e) => set(r, 'version', e.currentTarget.value)}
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
    <div class="columns">
      {@render addRule()}
      {#if file}
        <section class="stack tips">
          <h2>AssemblyScript の書き方</h2>
          <p>
            関数は <code>export function</code> で公開します。「イベント」で呼び出す順番を決めます。
          </p>
          <dl>
            <dt>札を1枚引く</dt>
            <dd><code>if (deck.length &gt; 0) deck[0].move(currentPlayer)</code></dd>
            <dt>この手番だけ値を記録する</dt>
            <dd><code>turnState["drawn"] = "1"</code></dd>
            <dt>同じ人に新しい手番を渡す</dt>
            <dd><code>nextTurn(currentPlayer)</code></dd>
            <dt>出し札の判定を終える</dt>
            <dd>
              <code>return accept()</code> で変更を確定し、<code>return reject("理由")</code> で取り消します。
            </dd>
          </dl>
        </section>
      {/if}
    </div>
  {/if}
  {#if error}<p role="alert" class="error">{error}</p>{/if}
</div>

{#snippet addRule()}
  <section class="stack panel">
    <h2>ルールを追加</h2>
    <div class="row add">
      <label class="field">
        新しい配置ID<input placeholder="例　myRule" bind:value={newFile} />
      </label>
      <label class="field">
        ひな形<select bind:value={kind}>
          <option value="event">{events[event]}（{event}）</option>
          <option value="draw">1枚引くボタン</option><option value="cut">
            57で場を流す
          </option><option value="common"> 共通関数 </option>
        </select>
      </label>
      <button on:click={create}>ルールを追加</button>
    </div>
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
    flex: 1 1 auto;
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
  .index {
    background: var(--surface);
    border-radius: var(--radius);
    text-align: center;
    padding: 4px 8px;
    min-width: 32px;
  }
  .filename {
    font-size: var(--sm);
    letter-spacing: 0;
  }
  .moves {
    margin-left: auto;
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
  .tips {
    font-size: var(--sm);
  }
  .tips dd {
    margin: 4px 0 12px;
    overflow-wrap: anywhere;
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
  @media (max-width: 767px) {
    .back {
      display: inline-flex;
      margin-left: auto;
    }
    .toolbar {
      gap: 8px;
    }
    .tabs {
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(4.9rem, 1fr));
      gap: 4px;
    }
    .tabs button {
      padding-inline: 0;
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
    .moves {
      margin-left: 0;
    }
  }
</style>
