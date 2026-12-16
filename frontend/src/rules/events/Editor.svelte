<script lang="ts">
  import { onDestroy, onMount } from 'svelte'
  import { call, go, me, remember, cached, toast, route } from '../../app'
  import { example as resolve, titles } from './catalog.js'
  import { preset, presets, type Preset } from '../types'
  import type { Room } from '../../play/api'
  import Workbench from './Workbench.svelte'
  import { takeLaunch } from '../launch'
  import Trial from '../Trial.svelte'
  import { configure } from './configure'
  import Board from './Board.svelte'
  import type { EventView, Form, Project } from './types'

  const files = import.meta.glob<string>('../../../../rules/presets/*/*.{toml,ts}', {
    eager: true,
    query: '?raw',
    import: 'default',
  })
  function example(id: string): Project {
    return resolve(id, files) as Project
  }
  let template = 'standard',
    project = example(template),
    file = '',
    launch: ReturnType<typeof takeLaunch>
  let count = 3,
    seed = 57,
    seconds = 60,
    access = 'private'
  let view: EventView | undefined,
    viewer = -2
  let busy = false,
    error = '',
    worker: Worker | undefined,
    timer = 0
  let slot = 'event-project.' + $me.id
  let draft = cached<Project | null>(slot, null)
  type Entry = {
    id: string
    name: string
    own: boolean
    latest: string
    author: string
    summary: string
    version: number
    format?: string
  }
  type Published = Entry & { project: Project; history: Entry[] }
  let publications: Entry[] = [],
    opened: Published | undefined,
    name = '',
    summary = ''
  let waiting: Room | undefined
  // The server only receives compiled code when creating a private table.
  // A host can reopen their own most recent copy on this device.
  let attached: Project | undefined
  const shelf = 'room-project.' + $me.id
  function keepSource(id: string, snapshot: Project) {
    const stored = cached<{ id: string; project: Project }[]>(shelf, [])
    remember(shelf, [{ id, project: snapshot }, ...stored.filter((x) => x.id !== id)].slice(0, 5))
  }
  async function list() {
    try {
      publications = (await call<Entry[]>('rules.list')).filter((r) => r.format === 'toml')
    } catch (e) {
      error = (e as Error).message
    }
  }
  async function open(id: string) {
    busy = true
    try {
      const entry = await call<Published>('rules.get', { id })
      if (!entry.project) throw Error('この作品のファイルが見つかりません。')
      opened = entry
      name = entry.own ? entry.name : ''
      summary = ''
      project = structuredClone(entry.project)
      template = 'published'
      file = ''
      error = ''
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = false
    }
  }
  async function remove(entry: Entry) {
    if (!confirm(entry.name + ' の公開を全版取り消しますか？')) return
    try {
      await call('rules.delete', { id: entry.id, latest: entry.id })
      if (opened?.latest === entry.id) opened = undefined
      await list()
    } catch (e) {
      error = (e as Error).message
    }
  }
  async function init() {
    const [, mode, id, n] = $route
    if (mode === 'position') {
      const next = takeLaunch()
      if (next) {
        load(next.settings.preset)
        count = next.seats
        project = configure(project, next.settings)
        if (next.sample || next.match || next.mode === 'trial') launch = next
      }
    } else if (mode === 'table') {
      try {
        const room = await call<Room>('play.room', { id })
        if (room.host !== $me.id || room.phase !== 'waiting')
          throw Error('ホストが待合室で変更できます。')
        waiting = room
        if (room.eventPreset) {
          attached = cached<{ id: string; project: Project }[]>(shelf, []).find(
            (x) => x.id === id,
          )?.project
          if (attached) load('attached')
        } else {
          load(room.config.settings.preset)
          project = configure(project, room.config.settings)
        }
      } catch (e) {
        error = (e as Error).message
      }
    } else if (mode === 'shared') await open(id)
    else if (['trial', 'edit', 'compose'].includes(mode)) {
      load(Object.hasOwn(titles, id) ? id : 'minimal')
      if (+n >= 2 && +n <= 16) count = +n
      if (mode === 'trial') await run('start')
    }
  }
  onMount(() => {
    void init()
  })
  function load(id: string) {
    opened = undefined
    name = summary = ''
    project =
      id === 'attached' && attached
        ? structuredClone(attached)
        : id === 'draft' && draft
          ? structuredClone(draft)
          : example(id)
    file = ''
    error = ''
    template = id
  }
  function save() {
    if (remember(slot, project)) {
      draft = structuredClone(project)
      toast('この端末に保存しました。')
    } else error = '保存できませんでした。ファイルに書き出してください。'
  }
  function download(name: string, data: string) {
    const url = URL.createObjectURL(new Blob([data], { type: 'text/plain' }))
    const link = document.createElement('a')
    link.href = url
    link.download = name
    link.click()
    setTimeout(() => URL.revokeObjectURL(url), 1000)
  }
  async function read(list: FileList | null) {
    if (!list) return
    try {
      const next = structuredClone(project)
      for (const f of Array.from(list)) {
        if (f.size > 512 * 1024) throw Error('1ファイル512KiB以内にしてください。')
        if (f.name.endsWith('.json')) {
          const data = JSON.parse(await f.text())
          if (
            typeof data?.toml !== 'string' ||
            !data.sources ||
            typeof data.sources !== 'object' ||
            Array.isArray(data.sources) ||
            Object.values(data.sources).some((v) => typeof v !== 'string')
          )
            throw Error('一式のファイルを確認してください。')
          next.toml = data.toml
          next.sources = data.sources
        } else if (f.name.endsWith('.toml')) next.toml = await f.text()
        else if (/^[A-Za-z_]\w*\.ts$/.test(f.name))
          next.sources[f.name.slice(0, -3)] = await f.text()
        else throw Error('TOMLか配置IDと同名の .ts を選んでください。')
      }
      project = next
      file = ''
      error = ''
    } catch (e) {
      error = (e as Error).message
    }
  }
  function stop() {
    worker?.terminate()
    worker = undefined
    clearTimeout(timer)
  }
  onDestroy(stop)
  async function run(op: string, input?: Form) {
    if (busy) return
    busy = true
    error = ''
    try {
      const build = ['start', 'build', 'publish', 'apply', 'validate'].includes(op)
      const snapshot = build ? structuredClone(project) : undefined
      const original =
        build &&
        Object.hasOwn(presets, template) &&
        JSON.stringify(snapshot) === JSON.stringify(example(template))
      const publication = {
        name: name.trim(),
        summary: summary.trim(),
        previous: opened?.own && opened.name === name.trim() ? opened.id : '',
      }
      if (build) {
        stop()
        worker = new Worker(new URL('./events.worker.ts', import.meta.url), { type: 'module' })
        viewer = -2
      }
      const result = await new Promise<any>((resolve, reject) => {
        timer = window.setTimeout(() => {
          stop()
          view = undefined
          reject(Error('実行時間を超えました。ルールを確認してください。'))
        }, 20000)
        worker!.onerror = () =>
          reject(Error('コンパイラを起動できません。再読み込みしてください。'))
        worker!.onmessage = ({ data }) =>
          data.error ? reject(Error(data.error)) : resolve(data.result)
        worker!.postMessage({
          op: build && op !== 'start' ? 'build' : 'events.' + op,
          project: snapshot,
          players: count,
          seed,
          viewer,
          input,
          revision: view?.revision,
        })
      })
      if (op === 'validate') toast('ビルドに成功しました。')
      else if (op === 'publish' && snapshot) {
        const sources = Object.fromEntries(
          result.preset.rules.map(({ id }: { id: string }) => [id, snapshot.sources[id]]),
        )
        const { id } = await call<{ id: string }>('rules.save', {
          ...publication,
          project: { toml: snapshot.toml, sources },
        })
        await open(id)
        await list()
        toast('プリセットを公開しました。')
      } else if (op === 'apply' && waiting) {
        await call('play.config', {
          id: waiting.id,
          setupRevision: waiting.setupRevision,
          config: {
            ...waiting.config,
            ranked: false,
            settings: preset(original ? (template as Preset) : 'standard'),
          },
          ...(original ? {} : { eventBundle: result }),
        })
        if (!original && snapshot) keepSource(waiting.id, snapshot)
        go('/room/' + waiting.id)
      } else if (op === 'build') {
        const room = await call<{ id: string }>('play.create', {
          ...(original ? { settings: preset(template as Preset) } : { eventBundle: result }),
          access,
          clock: { mode: seconds ? 'perTurn' : 'none', seconds, increment: 0 },
        })
        if (!original && snapshot) keepSource(room.id, snapshot)
        go('/room/' + room.id)
      } else view = result
    } catch (e) {
      error = (e as Error).message
    } finally {
      clearTimeout(timer)
      busy = false
    }
  }
</script>

{#if launch}
  <Trial
    settings={launch.settings}
    name={launch.title}
    seats={launch.seats}
    autoStart={true}
    entry={Array.isArray(launch.sample) ? launch.sample[0] : launch.sample}
    match={launch.match}
    close={() => (launch = undefined)}
  />
{:else}
  <div class="page stack">
    <div class="spread">
      <h1>{view ? view.name : 'TOMLプリセット'}</h1>
      {#if view}<button
          on:click={() => {
            stop()
            view = undefined
            busy = false
            error = ''
          }}
        >
          編集に戻る
        </button>
      {/if}
    </div>
    {#if error}<pre role="alert" class="error">{error}</pre>{/if}
    {#if view}
      <div class="row">
        <label>
          視点 <select
            bind:value={viewer}
            disabled={busy}
            on:change={() => queueMicrotask(() => run('view'))}
          >
            <option value={-2}>手番に合わせる</option><option value={-1}>観戦</option>
            {#each view.names as name, i}<option value={i}>{name}</option>{/each}
          </select>
        </label>
        <button disabled={busy || !view.undo} on:click={() => run('undo')}>1手戻す</button>
        <button disabled={busy || !view.redo} on:click={() => run('redo')}>1手進める</button>
        {#if !view.ranks.length}
          <button disabled={busy} on:click={() => run('timeout')}>時間切れ</button>
          <button disabled={busy} on:click={() => run('leave')}>手番の人が退出</button>
        {:else if !view.seriesFinished}
          <button
            disabled={busy}
            on:click={() => {
              seed++
              run('next')
            }}
          >
            次の局へ
          </button>
        {/if}
      </div>
      {#key view.turnNumber + '-' + viewer + '-' + view.turn}
        <Board
          {view}
          {busy}
          seat={viewer === -2 ? view.turn : viewer}
          preview={(form) => run('view', form)}
          act={(input) => run('act', input)}
        />
      {/key}
    {:else}
      <fieldset class="stack" disabled={busy}>
        {#if waiting}
          <p>現在の卓　{waiting.label}</p>
          {#if waiting.eventPreset && !attached}<p class="muted">
              この端末に元のファイルがありません。公開プリセットや下書きを開くか、ファイルを読み込んでください。
            </p>{/if}
          <div class="row">
            <button class="primary" on:click={() => run('apply')}>
              待合室に適用（非レート）
            </button><a href={'#/room/' + waiting.id}> 変更せず戻る </a>
          </div>
        {/if}
        <details
          on:toggle={(e) => {
            if (e.currentTarget.open) void list()
          }}
        >
          <summary>公開プリセットを開く</summary>
          {#each publications as r}
            <div class="row">
              <button on:click={() => open(r.id)}>
                {r.name} v{r.version}
              </button>{r.author}　{r.summary}
              {#if r.own}<button on:click={() => remove(r)}>公開を取り消す</button>{/if}
            </div>
          {:else}<p>公開プリセットはありません。</p>{/each}
        </details>
        {#if opened}
          <div class="row">
            <label>
              版を選択 <select value={opened.id} on:change={(e) => open(e.currentTarget.value)}>
                {#each opened.history as r}<option value={r.id}>
                    v{r.version}
                    {r.summary}
                  </option>{/each}
              </select>
            </label><a href={'#/rules/shared/' + opened.id} target="_blank" rel="noopener">
              この版の共有リンク
            </a>
          </div>
        {/if}
        <div class="row">
          <label>
            お手本 <select value={template} on:change={(e) => load(e.currentTarget.value)}>
              {#each Object.entries(titles) as [id, label]}<option value={id}>
                  {label}
                </option>{/each}
              {#if opened}<option value="published">{opened.name} v{opened.version}</option>{/if}
              {#if attached}<option value="attached">この端末から卓に適用した版</option>{/if}
              {#if draft}<option value="draft">この端末の下書き</option>{/if}
            </select>
          </label>
          <button on:click={save}>下書き保存</button>
          <button
            on:click={() =>
              download(
                file ? file + '.ts' : 'preset.toml',
                file ? project.sources[file] : project.toml,
              )}
          >
            このファイルを書き出す
          </button>
        </div>
        <Workbench bind:project bind:file />
        <div class="row">
          <button on:click={() => run('validate')}>ビルドを確認</button>
          <button on:click={() => download('preset.qk.json', JSON.stringify(project, null, 2))}>
            一式を書き出す
          </button>
        </div>
        <div class="row">
          <label>人数 <input type="number" min="2" max="16" bind:value={count} /></label>
          <label>配札番号 <input type="number" min="0" bind:value={seed} /></label>
          <button
            class="primary"
            disabled={busy || !(count >= 2 && count <= 16)}
            on:click={() => run('start')}
          >
            {busy ? 'ビルド中…' : '試し対局を始める'}
          </button>
        </div>
        <details>
          <summary>オンラインで遊ぶ</summary>
          <div class="row">
            <label>
              公開範囲 <select bind:value={access}>
                <option value="private">招待制</option><option value="public">公開</option>
              </select>
            </label>
            <label>
              手番の秒数（0で無制限） <input
                type="number"
                min="0"
                max="86400"
                bind:value={seconds}
              />
            </label>
            <button disabled={busy} on:click={() => run('build')}>部屋を作る</button>
          </div>
        </details>
        <details>
          <summary>プリセットを公開する</summary>
          <p>
            TOMLと、配置したルールのソースを公開します。同名の作品を更新するときは最新版を開いてください。
          </p>
          <div class="row">
            <label>作品名 <input bind:value={name} maxlength="40" /></label>
            <label>説明・変更点 <input bind:value={summary} maxlength="160" /></label>
            <button disabled={!name.trim()} on:click={() => run('publish')}>この版を公開</button>
          </div>
        </details>
        <details>
          <summary>ファイルを読み込む</summary>
          <label class="field">
            一式の .json または TOML と配置IDに対応する .ts を選択<input
              type="file"
              accept=".ts,.toml,.json"
              multiple
              on:change={(e) => read(e.currentTarget.files)}
            />
          </label>
        </details>
      </fieldset>
    {/if}
  </div>
{/if}

<style>
  fieldset {
    padding: 0;
    border: 0;
    min-width: 0;
    margin: 0;
  }
  input,
  select,
  label {
    max-width: 100%;
    min-width: 0;
  }
  input[type='number'] {
    width: 7rem;
  }
  pre {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    font-size: var(--sm);
  }
</style>
