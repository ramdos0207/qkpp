<script lang="ts">
  import { onDestroy, onMount, tick, untrack, type Snippet } from 'svelte'
  import { ArrowLeft, ArrowUpRight, Play } from '@lucide/svelte'
  import { TomlError } from 'smol-toml'
  import { call, go, me, remember, toast, route, online } from '../../app'
  import { BuildError } from '../../editor/diagnostics'
  import { example, titles, presetVersion } from './catalog.js'
  import { preset, presets, type Preset } from '../types'
  import { levels, type Room } from '../../play/api'
  import Library from './Library.svelte'
  import Publish from './Publish.svelte'
  import { keepSource, localProject, roomProject } from './projects'
  import ProjectFiles from './ProjectFiles.svelte'
  import Workbench from './Workbench.svelte'
  import { takeLaunch } from '../launch'
  import Trial from '../Trial.svelte'
  import Comparison from '../Comparison.svelte'
  import { buildProject, EventTrial } from './event-trial'
  import { configure } from './configure'
  import BotEditor from '../../play/BotEditor.svelte'
  import { exampleBot } from '../../play/bot-sources'
  import Board from './Board.svelte'
  import TrialFuel from './TrialFuel.svelte'
  import TrialSeats from './TrialSeats.svelte'
  import TrialSeries from './TrialSeries.svelte'
  import { botOptions, type SeriesPlan, type TrialSeat } from './trial-bots'
  import type { EventView, Form, Project, Publication, PublishData, WinEstimates } from './types'

  const files = import.meta.glob<string>('../../../../rules/presets/**/*.{toml,ts}', {
    eager: true,
    query: '?raw',
    import: 'default',
  })
  interface Props {
    botPreset?: string
    botHeader?: Snippet<[boolean]>
  }

  let { botPreset = '', botHeader }: Props = $props()
  // App remounts this screen for each route. Keep the table context when
  // following a link from its library, but never put it in a shared link.
  const tableId = untrack(() => (!botPreset && $route[1] === 'table' ? $route[2] : ''))
  const path = tableId ? '#/rules/table/' + encodeURIComponent(tableId) : '#/rules'
  const [mode, id, revision, players] = untrack(() =>
    botPreset
      ? [Object.hasOwn(titles, botPreset) ? 'compose' : 'shared', botPreset]
      : $route.slice(tableId ? 3 : 1),
  )
  const library = !mode
  let loading = $state(true)
  let template = $state<keyof typeof titles>()
  let version = $state('')
  let original = $state<Project>()!
  let project = $state<Project>()!
  let file = $state('')
  let invalidParams = $state(false)
  let launch: ReturnType<typeof takeLaunch> = $state()
  let count = $state(untrack(() => (botPreset ? 2 : 3))),
    seed = $state(57),
    seconds = $state(60),
    access = $state('private')
  let estimates = $state<WinEstimates>()
  let estimating = $state(false)
  let view = $state<EventView>(),
    viewer = $state(-2)
  let seats: TrialSeat[] = $state(Array.from({ length: 16 }, () => ({ kind: 'human', level: 3 })))
  let reference = $state('')
  let deals = $state(10),
    limit = $state(512)
  let series = $state<SeriesPlan>()
  let seriesButton = $state<HTMLButtonElement>()!
  let paused = $state(false)
  let botTimer = 0
  let currentSource = $state('')
  let originalSource = $state('')
  let botBuildId = $state('')
  let botLevel = $state(3)
  let showBot = $state(false)
  let editingBot = $state(false)
  let botEditor = $state<BotEditor>()!
  let workbench = $state<Workbench>()!
  let trialSeats = $state<TrialSeats>()!
  let busy = $state(false),
    error = $state('')
  let trial: EventTrial | undefined
  const account = $me.id
  const draft = localProject(account)
  let opened = $state<Publication>()
  let trialButton = $state<HTMLButtonElement>()!
  let trialHeading = $state<HTMLHeadingElement>()!
  let actions = $state<HTMLElement>()!
  let actionsHeight = $state(0)
  let editor = $state<HTMLElement>()!
  let scroll = 0
  let waiting = $state<Room>()

  function showError(node: HTMLElement) {
    node.scrollIntoView({ block: 'nearest' })
  }
  function jumpTo(area: HTMLElement) {
    area.focus({ preventScroll: true })
    area.scrollIntoView({ block: 'start' })
  }
  function schedule(automatic: boolean, pending: boolean, position?: EventView) {
    clearTimeout(botTimer)
    if (!automatic || pending) return
    botTimer = window.setTimeout(() => {
      if (!paused && view === position) void run('bot')
    }, 400)
  }
  function startSeries() {
    if (busy || !botsOnly || !validTrial || !validSeries) return
    scroll = window.scrollY
    series = { seats: active, deals, seed, limit }
  }
  async function resumeEditing() {
    const button = series ? seriesButton : trialButton
    stop()
    series = undefined
    view = undefined
    busy = false
    error = ''
    await tick()
    window.scrollTo(0, scroll)
    button.focus({ preventScroll: true })
  }
  // A host can reopen their own most recent copy on this device.
  let attached = $state<Project>()
  function load(next: Project) {
    if (!project) {
      originalSource = template || botPreset ? exampleBot(template) : ''
      reference = currentSource = originalSource
    }
    original = next
    project = $state.snapshot(next)
    file = ''
    error = ''
  }

  function loadExample(key: string, selected = presetVersion) {
    if (!Object.hasOwn(titles, key))
      throw Error('プリセットが見つかりません。一覧から選び直してください。')
    template = key as keyof typeof titles
    version = selected
    load(example(key, files, version) as Project)
  }

  async function open(id: string) {
    const entry = await call<Publication & { project: Project }>('rules.get', { id })
    if (!entry.project?.toml || !entry.project.sources)
      throw Error('プリセットのファイルが見つかりません。一覧から選び直してください。')
    opened = entry
    template = undefined
    load(entry.project)
  }

  async function init() {
    if (tableId) {
      const room = await call<Room>('play.room', { id: tableId })
      if (room.host !== $me.id || room.phase !== 'waiting')
        throw Error('ホストが待合室で変更できます。')
      waiting = room
      if (room.eventPreset) {
        attached = roomProject(account, tableId)
      }
    }
    if (library) return
    if (mode === 'position') {
      const next = takeLaunch()
      if (!next) throw Error('局面が見つかりません。元の画面から開き直してください。')
      count = next.seats
      if (!next.samples) {
        loadExample(next.settings.preset, next.settings.presetVersion)
        project = configure(project, next.settings)
      }
      if (next.samples || next.mode === 'trial') launch = next
    } else if (mode === 'current' && waiting) {
      if (attached) load(attached)
      else if (!waiting.eventPreset) {
        loadExample(waiting.config.settings.preset, waiting.config.settings.presetVersion)
        project = configure(project, waiting.config.settings)
      } else throw Error('この端末に元のファイルがありません。一覧から選び直してください。')
    } else if (mode === 'draft' && draft) load(draft)
    else if (mode === 'shared') await open(id)
    else if (mode === 'trial' || mode === 'compose') {
      loadExample(id, revision)
      if (Number.isInteger(+players) && +players >= 2 && +players <= 16) count = +players
    } else throw Error('プリセットが見つかりません。一覧から選び直してください。')
  }
  onMount(() => {
    init()
      .then(() => {
        loading = false
        if (mode === 'trial') void run('start')
      })
      .catch((e: Error) => {
        error = e.message
        loading = false
      })
  })

  function saveDraft() {
    if (remember('event-project.' + account, project)) toast('この端末に下書きを保存しました。')
    else error = '保存できませんでした。ファイルに書き出してください。'
  }
  function loadFiles(next: Project) {
    if (opened) {
      project = next
      file = ''
      error = ''
    } else {
      template = undefined
      load(next)
    }
  }
  function stop() {
    clearTimeout(botTimer)
    trial?.close()
    trial = undefined
    estimating = false
    estimates = undefined
  }
  let disposed = false
  onDestroy(() => {
    disposed = true
    stop()
  })
  async function reportBuildError(failure: BuildError) {
    if (failure.target === 'bot') showBot = true
    // Wait until the fieldset is enabled and the target editor is mounted.
    await tick()
    if (disposed) return
    if (failure.target === 'bot') void botEditor.report(failure.issues)
    else if (failure.target === 'reference') void trialSeats.report(failure.issues)
    else workbench.report(failure.issues)
  }
  async function run(op: string, input?: Form, publication?: PublishData) {
    if (busy) return
    if (op === 'undo' || op === 'redo') paused = true
    busy = true
    error = ''
    const session = (trial ??= new EventTrial())
    try {
      if (!$online) throw Error('接続していません。通信が戻ってからお試しください。')
      if (op === 'start' || view) {
        if (op === 'estimates' && view) {
          estimating = true
          const result = await session.ask<WinEstimates>('events.estimates', {
            revision: view.revision,
            level: botLevel,
          })
          if (!disposed && trial === session) estimates = result
          return
        }
        const deal = op === 'next' ? (seed + 1) >>> 0 : seed
        let result: EventView
        if (op === 'start') {
          const humans = bots.filter((b) => !b).length
          viewer = humans === 0 ? -1 : humans === 1 ? bots.indexOf(false) : -2
          paused = false
          result = await session.start<EventView>(
            project,
            referenceSource,
            {
              players: count,
              seed: deal,
              viewer,
              bots,
            },
            publishedId,
            { source: currentSource, buildId: botBuildId },
          )
        } else {
          result = await session.ask<EventView>('events.' + op, {
            seed: deal,
            viewer,
            bots,
            ...(op === 'bot' && view
              ? botOptions(
                  active[view.turn],
                  view.players.every((p, i) => !p.active || bots[i]),
                )
              : {}),
            ...(op === 'bot' && view && !bots[view.turn] ? { level: botLevel } : {}),
            input,
            revision: view?.revision,
          })
        }
        if (disposed || trial !== session) return
        if (op === 'start') scroll = window.scrollY
        if (op === 'next') {
          seed = deal
          paused = false
        }
        if (op !== 'view') estimates = undefined
        view = result
        if (op === 'start') {
          await tick()
          window.scrollTo(0, 0)
          trialHeading.focus({ preventScroll: true })
        }
        return
      }
      const snapshot = $state.snapshot(project)
      const useOfficial = official && (op === 'apply' || op === 'build')
      const buildId = useOfficial ? undefined : (publishedId ?? (await buildProject(snapshot)))
      if (op === 'validate' && publishedId) await session.ask('events.validate', { buildId })
      if (disposed || trial !== session) return
      if (op === 'validate') toast('ビルドに成功しました。')
      else if (op === 'publish' && publication) {
        const { id } = await call<{ id: string }>('rules.save', {
          ...publication,
          buildId,
        })
        if (disposed) return
        if (id === opened?.id) toast('この版は公開済みです。')
        else go(path + '/shared/' + id)
      } else if (op === 'apply' && waiting) {
        await call('play.config', {
          id: waiting.id,
          setupRevision: waiting.setupRevision,
          config: {
            ...waiting.config,
            ranked: false,
            settings: preset(official ?? 'standard'),
          },
          ...(official ? {} : { buildId }),
        })
        if (!official) keepSource(account, waiting.id, snapshot)
        go('/room/' + waiting.id)
      } else if (op === 'build') {
        const room = await call<{ id: string }>('play.create', {
          ...(official ? { settings: preset(official) } : { buildId }),
          access,
          clock: { mode: seconds ? 'perTurn' : 'none', seconds, increment: 0 },
        })
        if (!official) keepSource(account, room.id, snapshot)
        go('/room/' + room.id)
      }
    } catch (e) {
      if (disposed || trial !== session) return
      if (op === 'publish') throw e
      if (op === 'bot') paused = true
      if (session.lost || op === 'start') {
        view = undefined
        stop()
        busy = false
      }
      if (e instanceof TomlError && !botPreset) workbench.editToml()
      else if (e instanceof BuildError && e.issues.length && (e.target !== 'rule' || !botPreset))
        void reportBuildError(e)
      else error = (e as Error).message
    } finally {
      if (trial === session) {
        estimating = false
        busy = false
      }
    }
  }
  const validCount = $derived(Number.isInteger(count) && count >= 2 && count <= 16)
  const active = $derived(validCount ? seats.slice(0, count) : [])
  const bots = $derived(active.map((s) => s.kind !== 'human'))
  const botsOnly = $derived(validCount && bots.every(Boolean))
  const referenceSource = $derived(
    active.some((s) => s.kind === 'reference') ? reference : undefined,
  )
  $effect(() => {
    if (showBot) editingBot = true
  })
  const unchanged = $derived(JSON.stringify(original) === JSON.stringify(project))
  const official = $derived(
    unchanged && template && Object.hasOwn(presets, template) ? (template as Preset) : undefined,
  )
  const publishedId = $derived(unchanged ? opened?.buildId : undefined)
  const botTarget = $derived(official ?? publishedId ?? null)
  const validSeed = $derived(Number.isInteger(seed) && seed >= 0 && seed <= 4294967295)
  const validTrial = $derived(
    validCount && validSeed && (referenceSource === undefined || !!referenceSource.trim()),
  )
  const maxDeals = $derived(Math.min(Math.floor(1000 / count), 4294967296 - seed))
  const validSeries = $derived(
    Number.isInteger(deals) &&
      deals > 0 &&
      deals <= maxDeals &&
      Number.isInteger(limit) &&
      limit >= 1 &&
      limit <= 512,
  )
  const moving = $derived(!!view && !view.ranks.length && bots[view.turn] && !paused)
  $effect(() => {
    schedule(moving, busy, view)
  })
  const title = $derived(
    opened
      ? opened.name + ' v' + opened.version
      : template
        ? titles[template] + ' ' + version
        : original === draft
          ? 'この端末の下書き'
          : original === attached
            ? '待合室のプリセット'
            : '手元のファイル',
  )
</script>

{#if loading}
  <p class="empty" role="status">読み込んでいます。</p>
{:else if error && !project}
  <div class="page">
    <h1>{botPreset ? 'bot編集' : 'ルールとプリセット'}</h1>
    <p class="error" role="alert">{error}</p>
    {#if botPreset}<a href="#/bots">bot編集に戻る</a>
    {:else}<a href={library ? '#/rules' : path}>プリセット一覧に戻る</a>{/if}
  </div>
{:else if library}
  <div class="page">
    {#if waiting}
      <section class="spread waiting">
        <div>
          <h2>待合室のルールを変更</h2>
          <small>現在の卓　{waiting.label}</small>
        </div>
        <div class="row">
          <a href={'#/room/' + waiting.id}>変更せず戻る</a>
          {#if !waiting.eventPreset || attached}
            <a class="button" href={path + '/current'}>現在の設定を編集</a>
          {/if}
        </div>
        {#if waiting.eventPreset && !attached}
          <p class="warning">
            この端末に元のファイルがありません。プリセットか下書きを選んでください。
          </p>
        {/if}
      </section>
    {/if}
    <Library {path} draft={!!draft} />
  </div>
{:else if launch?.samples}
  <Comparison
    settings={launch.settings}
    seats={launch.seats}
    samples={launch.samples}
    edit={(settings) => {
      loadExample(settings.preset)
      project = configure(project, settings)
      launch = undefined
    }}
  />
{:else if launch}
  <Trial
    settings={launch.settings}
    name={launch.title}
    seats={launch.seats}
    autoStart={true}
    close={() => (launch = undefined)}
  />
{:else}
  {#if series}
    <TrialSeries
      current={currentSource}
      {botBuildId}
      plan={series}
      {project}
      {referenceSource}
      {publishedId}
      close={resumeEditing}
    />
  {:else if view}
    <div class="page">
      <div class="spread">
        <div class="row">
          <h1 bind:this={trialHeading} tabindex="-1">{view.name}</h1>
          <span class="tag">試し対局</span>
          <small class="muted">{count}人・配札番号 {seed}</small>
        </div>
        <button onclick={resumeEditing}><ArrowLeft size={16} />編集に戻る</button>
      </div>
      {#if error}<pre role="alert" class="error" {@attach showError}>{error}</pre>{/if}
      <div class="spread">
        <div class="row">
          <label class="viewer">
            視点 <select
              bind:value={viewer}
              disabled={busy}
              onchange={() => queueMicrotask(() => run('view'))}
            >
              <option value={-2}>
                {bots.some(Boolean) ? '人間の手番に合わせる' : '手番に合わせる'}
              </option><option value={-1}>観戦</option>
              {#each view.names as name, i}<option value={i}>{name}</option>{/each}
            </select>
          </label>
          <button disabled={busy || !view.undo} onclick={() => run('undo')}>1手戻す</button>
          <button disabled={busy || !view.redo} onclick={() => run('redo')}>1手進める</button>
        </div>
        <div class="row">
          {#if !estimates}
            <button disabled={busy || moving} onclick={() => run('estimates')}>
              {estimating ? '勝率を推定中…' : '推定勝率を表示'}
            </button>
          {/if}
          {#if !view.ranks.length}
            {#if bots.some(Boolean)}
              <button onclick={() => (paused = !paused)}>
                {paused ? 'botを再開' : 'botを一時停止'}
              </button>
            {/if}
            {#if view.hasBot || bots[view.turn]}
              <button disabled={busy || moving} onclick={() => run('bot')}>botに1手任せる</button>
            {/if}
            <button disabled={busy || moving} onclick={() => run('timeout')}>時間切れ</button>
            <button disabled={busy || moving} onclick={() => run('leave')}>手番の人が退出</button>
          {:else if !view.seriesFinished}
            <button class="primary" disabled={busy} onclick={() => run('next')}> 次の局へ </button>
          {/if}
        </div>
      </div>
      {#if bots.some(Boolean)}
        <div class="row">
          {#each active as seat, i}
            {#if seat.kind !== 'human'}
              <small class="tag">
                席{i + 1}　{seat.kind === 'reference'
                  ? '比較用'
                  : view.hasBot
                    ? '編集中'
                    : '汎用'}・{levels[seat.level]}
              </small>
            {/if}
          {/each}
          {#if paused && !view.ranks.length}<small role="status">botは一時停止中です。</small>{/if}
        </div>
      {/if}
      {#if view.fuel}
        <TrialFuel fuel={view.fuel} actor={view.names[view.log.at(-1)?.seat ?? -1]} />
      {/if}
      {#if estimates}
        <section class="stack" aria-label="推定勝率">
          <h2>推定勝率</h2>
          <div class="row">
            {#each estimates.history[view.revision - estimates.from] as rate, i}
              <span>{view.names[i]} <b class="num">{rate.toFixed(1)}%</b></span>
            {/each}
          </div>
          <small class="muted">{estimates.estimate}</small>
        </section>
      {/if}
      {#key view.turnNumber + '-' + viewer + '-' + view.turn}
        <Board
          {view}
          settings={unchanged && template && Object.hasOwn(presets, template)
            ? preset(template as Preset)
            : undefined}
          {bots}
          busy={busy || moving}
          seat={viewer === -2 ? (bots[view.turn] ? -1 : view.turn) : viewer}
          preview={(form) => run('view', form)}
          act={(input) => run('act', input)}
        />
      {/key}
    </div>
  {/if}
  <!-- Keep the selected tab, controls and undo history during a trial. -->
  <div hidden={!!view || !!series}>
    <fieldset class="page" disabled={busy}>
      {#if botPreset}
        {@render botHeader?.(currentSource !== originalSource)}
      {:else}
        <div class="spread">
          <div class="row title">
            <a href={path}><ArrowLeft size={16} />プリセット一覧</a>
            <h1>{title}</h1>
          </div>
          <div class="row tools">
            <button class="link jump" onclick={() => jumpTo(actions)}>対局へ</button>
            <fieldset class="row" disabled={invalidParams}>
              <ProjectFiles {project} {file} load={loadFiles} {saveDraft} />
              <Publish {opened} publish={(data) => run('publish', undefined, data)} />
            </fieldset>
          </div>
        </div>
        <div class="spread details">
          <div class="row">
            {#if opened}
              <span class="tag">
                {opened.own ? '自分の公開プリセット' : '作者　' + opened.author}
              </span>
              <a href={'#/rules/shared/' + opened.id} target="_blank" rel="noopener">
                この版の共有リンク
              </a>
            {:else if template}
              <span class="tag">
                {Object.hasOwn(presets, template) ? '公式プリセット' : '作例'}
              </span>
            {/if}
            {#if !unchanged}
              <small class="accent">変更あり</small>
              <button class="link" onclick={() => load(original)}>元の版に戻す</button>
            {/if}
          </div>
          <div class="row guide">
            <a href="#/guide/rules" target="_blank" rel="noopener">
              ルールの作り方<ArrowUpRight size={16} />
            </a>
            <a href="#/guide/assemblyscript" target="_blank" rel="noopener">
              AssemblyScript の書き方<ArrowUpRight size={16} />
            </a>
          </div>
        </div>
      {/if}
      {#if error && !view}
        <pre role="alert" class="error" {@attach showError}>{error}</pre>
      {/if}
      {#if waiting}
        <section class="spread waiting">
          <div>
            <h2>待合室のルールを変更</h2>
            <small>現在の卓　{waiting.label}（非レート）</small>
          </div>
          <div class="row">
            <a href={'#/room/' + waiting.id}>変更せず戻る</a>
            <button class="primary" disabled={invalidParams} onclick={() => run('apply')}>
              待合室に適用
            </button>
          </div>
        </section>
      {/if}
      <div class="workspace">
        <div bind:this={editor} tabindex="-1">
          {#snippet editBot()}
            <BotEditor
              bind:this={botEditor}
              trial
              standalone={!!botPreset}
              preset={template}
              bind:source={currentSource}
              bind:buildId={botBuildId}
              bind:level={botLevel}
              target={botTarget}
              label={title}
            />
          {/snippet}
          {#if botPreset}
            {@render editBot()}
          {:else}
            <details class="bot-editor" bind:open={showBot}>
              <summary>botを作る・公開する</summary>
              {#if editingBot}{@render editBot()}{/if}
            </details>
            <Workbench bind:this={workbench} bind:project bind:file bind:invalidParams />
          {/if}
        </div>
        <aside
          class="panel page"
          aria-label="対局"
          tabindex="-1"
          bind:this={actions}
          bind:clientHeight={actionsHeight}
          style:--height={actionsHeight + 'px'}
        >
          <section class="stack trial">
            <h2>試し対局</h2>
            <div class="deal">
              <label class="field">
                人数<input type="number" min="2" max="16" bind:value={count} />
              </label>
              <label class="field">
                配札番号<input type="number" min="0" max="4294967295" bind:value={seed} />
              </label>
            </div>
            <TrialSeats
              bind:this={trialSeats}
              bind:count
              bind:seats
              bind:reference
              current={currentSource}
              original={originalSource}
            />
            {#if !validCount}
              <small class="error">人数は2〜16の整数を指定してください。</small>
            {:else if referenceSource !== undefined && !referenceSource.trim()}
              <small class="error">「席とbotを設定」で比較用botの戦略を指定してください。</small>
            {:else if !validTrial}
              <small class="error">配札番号は0〜4294967295の整数を指定してください。</small>
            {/if}
            <button
              class="primary"
              bind:this={trialButton}
              disabled={busy || invalidParams || !validTrial}
              onclick={() => run('start')}
            >
              <Play size={16} />{busy ? 'ビルド中…' : '試し対局を始める'}
            </button>
            {#if botsOnly}
              <div class="deal">
                <label class="field">
                  配札数<input type="number" min="1" max={maxDeals} bind:value={deals} />
                </label>
                <label class="field">
                  1局の上限手数<input type="number" min="1" max="512" bind:value={limit} />
                </label>
              </div>
              {#if validSeries}
                <small>
                  同じ配札で席を順に交代します。{deals}通り × {count}席で計{deals * count}局です。
                </small>
              {:else if validSeed}
                <small class="error">
                  配札数は1〜{maxDeals}、上限手数は1〜512の整数を指定してください。
                </small>
              {/if}
              <button
                bind:this={seriesButton}
                disabled={busy || invalidParams || !validTrial || !validSeries}
                onclick={startSeries}
              >
                botで連戦する
              </button>
            {/if}
            {#if !botPreset}
              <button disabled={invalidParams} onclick={() => run('validate')}>
                ビルドを確認
              </button>
            {/if}
          </section>
          {#if !botPreset}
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
              <button disabled={invalidParams} onclick={() => run('build')}>部屋を作る</button>
            </section>
          {/if}
          <button class="link jump" onclick={() => jumpTo(editor)}>編集へ戻る</button>
        </aside>
      </div>
    </fieldset>
  </div>
{/if}

<style>
  .bot-editor {
    margin-bottom: 16px;
  }
  .bot-editor summary {
    font-weight: 700;
    padding-block: 8px;
  }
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
  .details a,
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
  .details {
    margin-top: -8px;
  }
  .guide {
    gap: 8px 16px;
  }
  aside section {
    gap: 12px;
  }
  .deal {
    display: grid;
    grid-template-columns: 2fr 3fr;
    align-items: end;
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
      padding: 16px;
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
