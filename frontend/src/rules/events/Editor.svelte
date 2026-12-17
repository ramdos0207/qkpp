<script lang="ts">
  import { onDestroy, onMount, tick } from 'svelte'
  import { ArrowLeft, ArrowUpRight, FolderOpen, Play, Save, X } from 'lucide-svelte'
  import { descriptions } from '../descriptions'
  import { call, go, me, remember, cached, toast, route } from '../../app'
  import { example as resolve, titles } from './catalog.js'
  import { preset, presets, type Preset } from '../types'
  import type { Room } from '../../play/api'
  import ProjectFiles from './ProjectFiles.svelte'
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
  let picker: HTMLDialogElement
  let query = ''
  let loading = false
  let pickerError = ''
  let trialButton: HTMLButtonElement
  let trialHeading: HTMLHeadingElement
  let actions: HTMLElement
  let actionsHeight = 0
  let editor: HTMLElement
  let scroll = 0
  let waiting: Room | undefined
  $: matching = publications.filter((r) =>
    [r.name, r.author, r.summary].join(' ').toLowerCase().includes(query.trim().toLowerCase()),
  )
  $: description = descriptions[template as keyof typeof descriptions]
  $: templateText = Object.hasOwn(titles, template) ? JSON.stringify(example(template)) : ''
  $: unchanged = !!templateText && JSON.stringify(project) === templateText

  function showPicker() {
    query = pickerError = ''
    picker.showModal()
    void list()
  }
  function showError(node: HTMLElement) {
    node.scrollIntoView({ block: 'nearest' })
  }
  function jumpTo(area: HTMLElement) {
    area.focus({ preventScroll: true })
    area.scrollIntoView({ block: 'start' })
  }
  async function resumeEditing() {
    stop()
    view = undefined
    busy = false
    error = ''
    await tick()
    window.scrollTo(0, scroll)
    trialButton.focus({ preventScroll: true })
  }
  // The server only receives compiled code when creating a private table.
  // A host can reopen their own most recent copy on this device.
  let attached: Project | undefined
  const shelf = 'room-project.' + $me.id
  function keepSource(id: string, snapshot: Project) {
    const stored = cached<{ id: string; project: Project }[]>(shelf, [])
    remember(shelf, [{ id, project: snapshot }, ...stored.filter((x) => x.id !== id)].slice(0, 5))
  }
  async function list() {
    loading = true
    try {
      publications = (await call<Entry[]>('rules.list')).filter((r) => r.format === 'toml')
    } catch (e) {
      pickerError = (e as Error).message
    } finally {
      loading = false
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
      if (picker.open) picker.close()
    } catch (e) {
      if (picker.open) pickerError = (e as Error).message
      else error = (e as Error).message
    } finally {
      busy = false
    }
  }
  async function remove(entry: Entry) {
    if (!confirm(entry.name + ' の公開を全版取り消しますか？')) return
    try {
      await call('rules.delete', { id: entry.id, latest: entry.id })
      if (opened?.latest === entry.id) {
        opened = undefined
        template = 'local'
      }
      await list()
    } catch (e) {
      pickerError = (e as Error).message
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
  function loadFiles(next: Project) {
    project = next
    if (!opened) template = 'local'
    file = ''
    error = ''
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
        build && Object.hasOwn(presets, template) && JSON.stringify(snapshot) === templateText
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
      } else {
        if (op === 'start') scroll = window.scrollY
        view = result
        if (op === 'start') {
          await tick()
          window.scrollTo(0, 0)
          trialHeading.focus({ preventScroll: true })
        }
      }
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
  {#if view}
    <div class="page">
      <div class="spread">
        <div class="row">
          <h1 bind:this={trialHeading} tabindex="-1">{view.name}</h1>
          <span class="tag">試し対局</span>
          <small class="muted">{count}人・配札番号 {seed}</small>
        </div>
        <button on:click={resumeEditing}><ArrowLeft size={16} />編集に戻る</button>
      </div>
      {#if error}<pre role="alert" class="error">{error}</pre>{/if}
      <div class="spread">
        <div class="row">
          <label class="viewer">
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
        </div>
        <div class="row">
          {#if !view.ranks.length}
            <button disabled={busy} on:click={() => run('timeout')}>時間切れ</button>
            <button disabled={busy} on:click={() => run('leave')}>手番の人が退出</button>
          {:else if !view.seriesFinished}
            <button
              class="primary"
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
    </div>
  {/if}
  <!-- Keep the selected tab, controls and undo history during a trial. -->
  <div hidden={!!view}>
    <fieldset class="page" disabled={busy}>
      <div class="spread">
        <div class="row title">
          <h1>ルールとプリセット</h1>
          <a href="#/guide/rules" target="_blank" rel="noopener">
            作り方<ArrowUpRight size={16} />
          </a>
        </div>
        <div class="row tools">
          <button class="link jump" on:click={() => jumpTo(actions)}>対局・公開へ</button>
          <div class="row">
            <ProjectFiles {project} {file} load={loadFiles} />
            <button on:click={save}><Save size={16} />下書き保存</button>
          </div>
        </div>
      </div>
      {#if error && !view}
        <pre role="alert" class="error" use:showError>{error}</pre>
      {/if}
      {#if waiting}
        <section class="spread waiting">
          <div>
            <h2>待合室のルールを変更</h2>
            <small>現在の卓　{waiting.label}</small>
          </div>
          <div class="row">
            <a href={'#/room/' + waiting.id}>変更せず戻る</a>
            <button class="primary" on:click={() => run('apply')}>待合室に適用（非レート）</button>
          </div>
          {#if waiting.eventPreset && !attached}
            <p class="warning">
              この端末に元のファイルがありません。公開プリセットや下書きを開くか、ファイルを読み込んでください。
            </p>
          {/if}
        </section>
      {/if}
      <div class="workspace">
        <div class="stack">
          <section class="panel stack origin">
            <div class="row">
              <label class="field">
                お手本
                <select value={template} on:change={(e) => load(e.currentTarget.value)}>
                  <optgroup label="公式プリセット">
                    {#each Object.entries(titles) as [id, label]}
                      {#if Object.hasOwn(presets, id)}<option value={id}>{label}</option>{/if}
                    {/each}
                  </optgroup>
                  <optgroup label="作例">
                    <option value="doubt">{titles.doubt}</option>
                    <option value="minimal">{titles.minimal}</option>
                  </optgroup>
                  {#if opened}<option value="published">
                      {opened.name} v{opened.version}
                    </option>{/if}
                  {#if attached}<option value="attached">この端末から卓に適用した版</option>{/if}
                  {#if draft}<option value="draft">この端末の下書き</option>{/if}
                  {#if template === 'local'}<option value="local">手元のファイル</option>{/if}
                </select>
              </label>
              <button on:click={showPicker} aria-haspopup="dialog">
                <FolderOpen size={18} />公開プリセットを開く
              </button>
            </div>
            {#if opened}
              <div class="row">
                <label class="field">
                  版を選択
                  <select value={opened.id} on:change={(e) => open(e.currentTarget.value)}>
                    {#each opened.history as r}<option value={r.id}>
                        v{r.version}　{r.summary}
                      </option>{/each}
                  </select>
                </label>
                <a href={'#/rules/shared/' + opened.id} target="_blank" rel="noopener">
                  この版の共有リンク
                </a>
              </div>
            {:else if description && unchanged}
              <small class="muted">{description}</small>
            {:else if description}
              <div class="row notice">
                <small class="accent">お手本から変更あり</small>
                <button class="link" on:click={() => load(template)}>お手本に戻す</button>
              </div>
            {/if}
          </section>
          <div bind:this={editor} tabindex="-1">
            <Workbench bind:project bind:file />
          </div>
        </div>
        <aside
          class="panel page"
          aria-label="対局と公開"
          tabindex="-1"
          bind:this={actions}
          bind:clientHeight={actionsHeight}
          style:--height={actionsHeight + 'px'}
        >
          <section class="stack trial">
            <div class="stack">
              <h2>試し対局</h2>
              <small class="muted">この端末で試します。履歴や成績には残りません。</small>
            </div>
            <div class="deal">
              <label class="field">
                人数<input type="number" min="2" max="16" bind:value={count} />
              </label>
              <label class="field">配札番号<input type="number" min="0" bind:value={seed} /></label>
            </div>
            <button
              class="primary"
              bind:this={trialButton}
              disabled={busy || !(count >= 2 && count <= 16)}
              on:click={() => run('start')}
            >
              <Play size={16} />{busy ? 'ビルド中…' : '試し対局を始める'}
            </button>
            <button on:click={() => run('validate')}>ビルドを確認</button>
          </section>
          <section class="stack">
            <h2>オンラインで遊ぶ</h2>
            <label class="field">
              公開範囲 <select bind:value={access}>
                <option value="private">招待制</option><option value="public">公開</option>
              </select>
            </label>
            <label class="field">
              手番の秒数（0で無制限）<input
                type="number"
                min="0"
                max="86400"
                bind:value={seconds}
              />
            </label>
            <button on:click={() => run('build')}>部屋を作る</button>
          </section>
          <section class="stack">
            <h2>プリセットを公開する</h2>
            <small class="muted">
              TOMLとソースも公開します。更新時は最新版を開き、同じ作品名で公開してください。
            </small>
            <label class="field">作品名<input bind:value={name} maxlength="40" /></label>
            <label class="field">
              説明・変更点<input bind:value={summary} maxlength="160" />
            </label>
            <button disabled={!name.trim()} on:click={() => run('publish')}> この版を公開 </button>
          </section>
          <button class="link jump" on:click={() => jumpTo(editor)}>編集へ戻る</button>
        </aside>
      </div>
    </fieldset>
  </div>
  <dialog bind:this={picker} aria-labelledby="picker-title">
    <div class="stack">
      <div class="spread">
        <h2 id="picker-title">公開プリセット</h2>
        <button class="icon" aria-label="閉じる" on:click={() => picker.close()}>
          <X size={20} />
        </button>
      </div>
      {#if pickerError}<p role="alert" class="error">{pickerError}</p>{/if}
      <input
        type="search"
        aria-label="公開プリセットを検索"
        placeholder="作品名・作者・説明で検索"
        bind:value={query}
      />
      {#if loading}
        <p class="empty" role="status">読み込んでいます。</p>
      {:else if !pickerError}
        {#each matching as r}
          <article class="stack">
            <div class="spread">
              <button class="link" disabled={busy} on:click={() => open(r.id)}>
                {r.name} v{r.version}
              </button>
              {#if r.own}<button disabled={busy} on:click={() => remove(r)}>
                  公開を取り消す
                </button>{/if}
            </div>
            <small class="muted">{r.author}</small>
            {#if r.summary}<p>{r.summary}</p>{/if}
          </article>
        {:else}
          <p class="empty">
            {publications.length
              ? '一致する作品がありません。検索語を変えてください。'
              : '公開プリセットはありません。'}
          </p>
        {/each}
      {/if}
    </div>
  </dialog>
{/if}

<style>
  .workspace {
    display: grid;
    grid-template-columns: minmax(0, 1fr) clamp(248px, 26%, 296px);
    gap: 32px;
    align-items: start;
  }
  .title {
    gap: 16px;
  }
  .title a,
  .viewer {
    display: inline-flex;
    align-items: center;
    font-size: var(--sm);
    gap: 4px;
  }
  .viewer select {
    width: auto;
  }
  @media (min-width: 768px) {
    .jump:not(:focus-visible) {
      position: absolute;
      clip-path: inset(50%);
    }
  }
  .origin {
    padding: 16px 24px;
    gap: 8px;
  }
  .origin .row {
    gap: 12px;
    align-items: end;
  }
  .origin .notice {
    align-items: center;
  }
  .origin .field {
    flex: 1 1 15rem;
  }
  .origin a {
    font-size: var(--sm);
    padding-block: 8px;
  }
  .trial .stack,
  article {
    gap: 4px;
  }
  aside section {
    gap: 12px;
  }
  .deal {
    display: grid;
    grid-template-columns: 2fr 3fr;
    gap: 12px;
  }
  aside section + section {
    padding-top: 16px;
    border-top: 2px solid var(--line);
  }
  aside {
    padding: 24px;
    position: sticky;
    /* Let tall forms scroll until their last action is in view. */
    top: min(16px, calc(100dvh - var(--height) - 16px));
    scroll-margin-top: 16px;
  }
  .waiting {
    background: var(--subtle);
    padding: 16px;
    border-radius: var(--large-radius);
  }
  dialog {
    width: 560px;
  }
  article {
    border-top: 2px solid var(--line);
    padding-top: 16px;
  }
  article .link {
    text-align: start;
    font-size: var(--md);
    min-height: 44px;
  }
  pre {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    font-size: var(--sm);
  }
  @media (max-width: 767px) {
    .workspace {
      grid-template-columns: minmax(0, 1fr);
      gap: 24px;
    }
    aside {
      position: static;
    }
    .origin,
    aside {
      padding: 16px;
    }
    .origin button:not(.link) {
      flex-grow: 1;
    }
    .tools {
      flex-grow: 1;
      justify-content: flex-end;
    }
    .jump {
      display: inline-flex;
      margin-right: auto;
    }
    .page {
      gap: 16px;
    }
  }
</style>
