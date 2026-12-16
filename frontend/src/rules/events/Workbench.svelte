<script lang="ts">
  import { parse, stringify } from 'smol-toml'
  import { ArrowUp, ArrowDown, CodeXml, Undo2, Redo2 } from 'lucide-svelte'
  import { tick } from 'svelte'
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
    penalty: '誤宣言で引く枚数（−1で出した枚数）',
    kind: '出せる数',
    base: '進数',
    refill: '山札の補充',
    openHands: '手札を全員に公開',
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
    if (isAction) actionId = ''
    else displayId = ''
    commit()
  }
  function removeControl(k: string, i: number) {
    if (!p) return
    const id = p[k][i].id
    for (const g of p.groups ?? [])
      if (Array.isArray(g[k])) g[k] = g[k].filter((x: string) => x !== id)
    move(p[k], i, -1)
  }
  function indent(e: KeyboardEvent) {
    if (e.key !== 'Tab' || e.shiftKey || e.altKey || e.ctrlKey || e.metaKey) return
    e.preventDefault()
    code.setRangeText('  ', code.selectionStart, code.selectionEnd, 'end')
    code.dispatchEvent(new Event('input'))
  }
</script>

<div class="stack work">
  <div class="spread">
    <div class="row" role="group" aria-label="編集する項目">
      {#each tabs as label, i}<button
          aria-pressed={tab === i}
          class:primary={tab === i}
          on:click={() => {
            tab = i
            kind = i === 1 ? 'event' : 'common'
          }}
        >
          {label}
        </button>{/each}
    </div>
    <div class="row">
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
  {#if error}<p role="alert" class="error">{error}</p>{/if}
  {#if parsed.issue}<p class="error">TOMLを確認してください。{parsed.issue}</p>
    <button on:click={() => edit('')}>TOMLを修正</button>{/if}
  {#if p && tab === 0}
    <section class="panel stack">
      <label class="field">
        ゲーム名<input
          value={p.name ?? ''}
          maxlength="80"
          on:change={(e) => set(p!, 'name', e.currentTarget.value)}
        />
      </label>
      <div class="row">
        <b>ルール {placements.length}件</b><span>操作 {p.actions.length}件</span><span>
          表示 {p.displays.length}件
        </span>
      </div>
      <p class="muted">
        「イベント」で判定の順番を、「ボタン・表示」で手番の操作を決めます。TOML と AssemblyScript
        は「コード」で編集できます。
      </p>
      <div class="grid">
        {#each Object.entries(p.params) as [k, v]}
          {#if typeof v === 'boolean'}<label class="check">
              <input
                type="checkbox"
                checked={v}
                on:change={(e) => set(p!.params, k, e.currentTarget.checked)}
              />{labels[k] ?? k}
            </label>
          {:else if typeof v === 'string' || typeof v === 'number'}
            <label class="field">
              {labels[k] ?? k}
              {#if k === 'refill'}<select
                  value={v}
                  on:change={(e) => set(p!.params, k, e.currentTarget.value)}
                >
                  <option value="fifo">古い順</option><option value="shuffle">
                    シャッフル
                  </option><option value="none">補充しない</option>
                </select>
              {:else if typeof v === 'number'}<input
                  type="number"
                  value={v}
                  on:change={(e) => set(p!.params, k, e.currentTarget.valueAsNumber)}
                />
              {:else}<input
                  value={v}
                  on:change={(e) => set(p!.params, k, e.currentTarget.value)}
                />{/if}
            </label>{/if}
        {/each}
      </div>
      <details>
        <summary>設定項目を追加</summary>
        <div class="row">
          <label class="field">キー<input bind:value={key} /></label><label class="field">
            初期値<input bind:value={param} />
          </label>
          <button on:click={changeParam}>項目を追加</button>
        </div>
        <small>
          整数、true、false、その他は文字列として保存します。ルールから params で読めます。
        </small>
      </details>
      <h3>デッキ</h3>
      <div class="grid">
        <label class="field">
          組数<select
            value={typeof p.deck.copies === 'object' ? 'auto' : 'fixed'}
            on:change={(e) =>
              set(p!.deck, 'copies', e.currentTarget.value === 'auto' ? { playersPerCopy: 4 } : 1)}
          >
            <option value="auto">人数に応じて増やす</option><option value="fixed">固定</option>
          </select>
        </label>
        {#if typeof p.deck.copies === 'object'}<label class="field">
            1組あたりの人数<input
              type="number"
              min="1"
              max="16"
              value={p.deck.copies.playersPerCopy}
              on:change={(e) => set(p!.deck.copies, 'playersPerCopy', +e.currentTarget.value)}
            />
          </label>
        {:else}<label class="field">
            デッキ数<input
              type="number"
              min="1"
              max="16"
              value={p.deck.copies ?? 1}
              on:change={(e) => set(p!.deck, 'copies', +e.currentTarget.value)}
            />
          </label>{/if}
        <label class="field">
          1組のジョーカー<input
            type="number"
            min="0"
            max="54"
            value={p.deck.jokers ?? 2}
            on:change={(e) => set(p!.deck, 'jokers', +e.currentTarget.value)}
          />
        </label>
      </div>
      <details>
        <summary>札ごとの枚数を変更</summary>
        {#each Array.from('A23456789TJQK') as rank}
          <div class="ranks">
            <b class="num">{rank}</b>{#each Array.from('shdc') as suit, i}
              <label class="field">
                {'♠♥♦♣'[i]}<input
                  aria-label={rank + suit + 'の枚数'}
                  type="number"
                  min="0"
                  max="16"
                  value={p.deck.cards?.[rank + suit] ?? 1}
                  on:change={(e) => {
                    p!.deck.cards ??= {}
                    set(p!.deck.cards, rank + suit, +e.currentTarget.value)
                  }}
                />
              </label>
            {/each}
          </div>{/each}
      </details>
    </section>
  {:else if p && tab === 1}
    <section class="stack panel">
      <label class="field">
        実行のタイミング<select bind:value={event}>
          {#each Object.entries(events) as [id, label]}<option value={id}>
              {label}　{id}（{p.events[id]?.length ?? 0}）
            </option>{/each}
        </select>
      </label>
      <p class="muted">
        {event === 'onPlay'
          ? '上から順に判定し、accept または reject で打ち切ります。return だけなら次に進みます。'
          : '上から順に実行します。'}
      </p>
      {#each order as id, i}
        <div class="spread step">
          <div>
            <b class="num">{i + 1}</b>　{placements.find((r) => r.id === id)?.rule ?? id}<small
              class="muted"
            >
              　{id}.ts
            </small>
          </div>
          <div class="row">
            <button aria-label={id + 'を上へ'} disabled={!i} on:click={() => move(order, i, i - 1)}>
              <ArrowUp size={16} />
            </button>
            <button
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
      <div class="row">
        {#each providers.filter((x) => x.fn === event && !order.includes(x.id)) as x}<button
            on:click={() => register(x.id)}
          >
            ＋ {x.id} を登録
          </button>{/each}
      </div>
      <details>
        <summary>共通関数の提供元</summary>
        {#each Object.entries(p.functions) as [fn, id]}
          <div class="spread step">
            <label>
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
        {#each providers.filter((x) => !(x.fn in events) && !p!.functions[x.fn]) as x}<button
            on:click={() => set(p!.functions, x.fn, x.id)}
          >
            ＋ {x.fn}（{x.id}）
          </button>{/each}
      </details>
    </section>
  {:else if p && tab === 2}
    <section class="panel stack">
      <h3>手番の操作</h3>
      <datalist id="functions">
        {#each providers.filter((x) => !(x.fn in events)) as x}<option value={x.fn}>
            {x.id}.ts
          </option>{/each}
      </datalist>
      {#each p.actions as a, i}
        <details>
          <summary>
            {typeof a.label === 'string' ? a.label : a.id}　<small>
              {a.id === 'play' ? 'onPlay' : a.onClick}
            </small>
          </summary>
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
            <button disabled={!i} on:click={() => move(p!.actions, i, i - 1)}>上へ</button>
            {#if a.id !== 'play'}<button on:click={() => removeControl('actions', i)}>
                ボタンを削除
              </button>{/if}
          </div>
        </details>
      {/each}
      <div class="row">
        <input aria-label="操作ID" placeholder="操作ID" bind:value={actionId} /><button
          on:click={() => addControl(true)}
        >
          ボタンを追加
        </button>
      </div>
      <h3>状態の表示</h3>
      {#each p.displays as d, i}
        <details>
          <summary>
            {typeof d.label === 'string' ? d.label : d.id}　<small>{d.position}</small>
          </summary>
          <div class="grid">
            <label class="field">
              表示位置<select
                value={d.position}
                on:change={(e) => set(d, 'position', e.currentTarget.value)}
              >
                {#each [['game', 'ゲーム'], ['field', '場'], ['player', 'プレイヤー'], ['hand', '手札'], ['actions', '操作']] as [k, l]}<option
                    value={k}
                  >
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
          <button on:click={() => removeControl('displays', i)}>表示を削除</button>
        </details>
      {/each}
      <div class="row">
        <input aria-label="表示ID" placeholder="表示ID" bind:value={displayId} /><button
          on:click={() => addControl(false)}
        >
          状態表示を追加
        </button>
      </div>
    </section>
  {/if}
  {#if tab === 1 || tab === 3}
    <div class="row">
      <input aria-label="新しい配置ID" placeholder="新しい配置ID" bind:value={newFile} />
      <select aria-label="ひな形" bind:value={kind}>
        <option value="event">{events[event]}（{event}）</option>
        <option value="draw">1枚引くボタン</option><option value="cut">57で場を流す</option><option
          value="common"
        >
          共通関数
        </option>
      </select>
      <button on:click={create}>ルールを追加</button>
    </div>
  {/if}
  <div hidden={tab !== 3} class="source">
    <div class="row">
      <label>
        編集するファイル <select value={file} on:change={(e) => choose(e.currentTarget.value)}>
          <option value="">preset.toml</option>
          {#each Object.keys(project.sources) as id}<option value={id}>{id}.ts</option>{/each}
        </select>
      </label>
      {#if file}<button on:click={() => remove(file)}>配置を削除</button>{/if}
    </div>
    {#if file}
      <details>
        <summary>AssemblyScript の書き方</summary>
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
      </details>
      {#each placements.filter((x) => x.id === file) as r}
        <div class="row">
          <label>
            ルール名 <input
              value={r.rule}
              on:change={(e) => set(r, 'rule', e.currentTarget.value)}
            />
          </label>
          <label>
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
</div>

<style>
  .work,
  .source {
    min-width: 0;
  }
  .work :is(input, select, label, button, details) {
    min-width: 0;
    max-width: 100%;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(200px, 100%), 1fr));
    gap: 12px;
    margin: 12px 0;
  }
  .step {
    padding: 8px 0;
    border-bottom: 1px solid var(--line);
    overflow-wrap: anywhere;
  }
  .ranks {
    display: grid;
    grid-template-columns: 24px repeat(4, minmax(0, 1fr));
    gap: 4px;
    align-items: center;
  }
  .ranks input {
    width: 100%;
    padding-inline: 4px;
  }
  .source dd {
    margin: 4px 0 12px;
    overflow-wrap: anywhere;
  }
  .source textarea {
    font-family: monospace;
    font-size: var(--sm);
    line-height: 1.6;
    width: 100%;
    height: clamp(16rem, 45vh, 40rem);
    tab-size: 2;
    margin: 12px 0;
    white-space: pre;
  }
  .source .row {
    margin-top: 8px;
  }
</style>
