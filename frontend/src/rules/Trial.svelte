<script module lang="ts">
  // Remember only the input conditions. Cards, edits and public-hand
  // overrides are specific to the trial that created them.
  export interface TrialDeal {
    players: number
    first: number | null
    seed: number
    level: number
  }
</script>

<script lang="ts">
  import { onMount, tick, untrack } from 'svelte'
  import { ArrowLeft, CornerUpLeft, CornerUpRight } from '@lucide/svelte'
  import { botLevels, levels, type Active, type Send } from '../play/api'
  import { localTable } from '../play/local'
  import { seating } from '../play/setup'
  import { editPosition } from '../numbers/api'
  import Hand from '../play/Hand.svelte'
  import Surface from '../play/Surface.svelte'
  import {
    presetLabel,
    hasRule,
    openHandsLabel,
    type View,
    type Settings,
    type Candidate,
    type Review,
    type Action,
  } from './types'
  import { declaration, describeResult, type Result, type Scenario } from './samples'
  import { declaration as notation } from '../numbers/position-scenario'
  import { prepareLayout, currentLayout, openPosition } from './trial-position'
  import TrialPosition from './TrialPosition.svelte'
  import { TrialSession } from './trial-session'

  interface Props {
    settings: Settings
    name: string
    seats?: number
    entry?: Scenario
    autoStart?: boolean
    close: () => void
    backLabel?: string
    previousDeal?: TrialDeal
  }

  let {
    settings,
    name,
    seats = 2,
    entry,
    autoStart = false,
    close,
    backLabel = '編集に戻る',
    previousDeal = $bindable(),
  }: Props = $props()

  interface Report {
    view: View
    previous: number[]
    round: number
    length?: number
    seed: number
    score: string
  }
  const trial = new TrialSession()
  let report = $state<Report>()
  let spectator = $state<View>()
  let players = $state(untrack(() => seats))
  let seed = $state(57)
  let first: number | null = $state(null)
  let level = $state(3)
  let rememberLevel = false
  let openHands = $state(untrack(() => settings.openHands))
  let activeSettings = $state(untrack(() => settings))
  let busy = $state(false)
  let failure = $state('')
  let header = $state<HTMLElement>()!
  let options = $state(true)
  let manual = $state(untrack(() => !!entry))
  let layout = $state(untrack(() => prepareLayout(settings, players, seed)))
  let initial = $state<{ index: number; action: Action }>()
  let copied = $state(false)
  let inspection:
    (Result & { view: View; index: number; action: Action; rejected: boolean }) | undefined =
    $state()
  let output = $state<HTMLElement>()!

  function adaptDeal(deal: TrialDeal, config: Settings) {
    const count = seating(config, deal.players).seats
    const automatic =
      hasRule(config, 'diamondStart') || (deal.first !== null && deal.first >= count)
    return { ...deal, players: count, first: automatic ? null : deal.first }
  }
  function repeatDeal() {
    if (busy || !repeat) return
    players = repeat.players
    first = repeat.first
    seed = repeat.seed
    level = repeat.level
    start()
  }
  function selectLevel(event: Event) {
    level = Number((event.currentTarget as HTMLSelectElement).value)
    if (rememberLevel && previousDeal) previousDeal = { ...previousDeal, level }
  }

  onMount(() => {
    header.focus()
    if (entry) {
      try {
        layout = prepareLayout(settings, players, seed, entry)
        void startManual()
      } catch (e) {
        failure = (e as Error).message
      }
    } else if (autoStart) start()
    return () => trial.close()
  })
  async function request<T>(op: string, fields: object = {}): Promise<T> {
    if (busy) throw new Error('処理中です。少しお待ちください。')
    busy = true
    failure = ''
    try {
      return await trial.ask<T>(op, fields)
    } finally {
      if (trial.lost) {
        options = true
        report = undefined
        spectator = undefined
      }
      busy = false
    }
  }
  async function inspect(index: number, attempt?: Action) {
    if (busy || !report) return
    const action = attempt ?? report.view.log[index]?.action
    if (action?.type !== 'play') return
    const previous = failure
    try {
      const result = await request<Result & { view: View }>('inspectPlay', {
        index,
        action: attempt,
      })
      inspection = { ...result, index, action, rejected: !!attempt }
      if (attempt) failure = previous
      await tick()
      output?.scrollIntoView({ block: 'nearest' })
    } catch (e) {
      failure = previous || (e as Error).message
    }
  }
  const send: Send = async (op, data) => {
    try {
      const next = await request<Report>(op, data)
      if (op === 'start') {
        activeSettings = { ...settings, openHands }
        previousDeal = { players, seed, first, level }
        rememberLevel = true
        options = false
      }
      if (op === 'next') seed = next.seed
      if (op === 'next' || op === 'start') initial = undefined
      report = next
      inspection = undefined
      spectator = undefined
      return true
    } catch (e) {
      failure = (e as Error).message
      const action = (data as { action?: Action } | undefined)?.action
      if (op === 'action' && action?.type === 'play' && !spectator) await inspect(length, action)
      return false
    }
  }
  async function spectate() {
    if (spectator) {
      spectator = undefined
      return
    }
    try {
      spectator = await request<View>('spectate')
      inspection = undefined
    } catch (e) {
      failure = (e as Error).message
    }
  }
  async function startManual() {
    try {
      const cfg = { ...settings, openHands }
      const input = openPosition(layout, cfg, players, seed)
      let next = await request<Report>('position', input)
      report = undefined
      inspection = undefined
      spectator = undefined
      if (layout.drew) {
        if (next.view.noDraw)
          throw new Error('この局面ではドローできません。ドロー済みのチェックを外してください。')
        next = await request<Report>('action', { index: 0, action: { type: 'draw' } })
      }
      initial = layout.proposal.trim()
        ? { index: next.view.log.length, action: declaration(layout.proposal, settings).action }
        : undefined
      activeSettings = cfg
      rememberLevel = false
      report = next
      options = false
      copied = false
      header.focus()
    } catch (e) {
      failure = (e as Error).message
      options = true
    }
  }
  async function capture() {
    try {
      const review = await request<Review>('analyze')
      if (review.view.hands.some((h) => h.length === 0) || review.view.left.length) {
        failure =
          '上がった席や退出した席があるため、この局面はコピーできません。手順を戻してください。'
        return
      }
      layout = currentLayout(review)
      players = layout.hands.length
      openHands = activeSettings.openHands
      copied = true
      manual = true
      options = true
      header.focus()
    } catch (e) {
      failure = (e as Error).message
    }
  }
  function start() {
    if (busy) return
    if (!Number.isInteger(seed) || seed < 0 || seed > 4294967295) {
      failure = '配札番号は0〜4294967295の整数を指定してください。'
      return
    }
    if (manual) void startManual()
    else void send('start', { settings: { ...settings, openHands }, players, seed, first })
  }
  function copyToLearning() {
    try {
      const {
        settings: cfg,
        hands,
        deck,
        field,
        turn,
        revolution,
      } = openPosition(
        { ...layout, drew: false, proposal: '' },
        { ...settings, openHands },
        players,
        seed,
      )
      editPosition($state.snapshot({ settings: cfg, hands, deck, field, turn, revolution }))
    } catch (e) {
      failure = (e as Error).message
    }
  }
  function makeRoom(data: Report, cfg: Settings): Active {
    const names = data.view.hands.map((_, i) => '席' + (i + 1))
    return {
      ...localTable(data.view, cfg, names, name),
      previous: data.previous,
      round: data.round,
      practice: true,
    }
  }
  const room = $derived(report ? makeRoom(report, activeSettings) : undefined)
  const length = $derived(room?.view.log.length ?? 0)
  const lastPlay = $derived(room?.view.log.map((m) => m.action.type).lastIndexOf('play') ?? -1)
  const furthest = $derived(report?.length ?? length)
  $effect(() => {
    if (first !== null && first >= players) first = null
  })
  const repeat = $derived(previousDeal ? adaptDeal(previousDeal, settings) : undefined)
</script>

<div class="page">
  <div class="spread">
    <div class="row">
      <h1 bind:this={header} tabindex="-1">試し対局</h1>
      <strong class="muted">{name || presetLabel(settings)}</strong>
    </div>
    <div class="row">
      {#if report}
        <button disabled={busy} aria-expanded={options} onclick={() => (options = !options)}>
          配札の設定
        </button>
      {/if}
      <button disabled={busy} onclick={close}><ArrowLeft size={16} />{backLabel}</button>
    </div>
  </div>
  {#if options}
    <form
      class="panel stack"
      onsubmit={(event) => {
        event.preventDefault()
        start()
      }}
    >
      {#if !report && !manual && repeat}
        <div class="spread reuse">
          <small>
            配札番号{repeat.seed}・{repeat.players}人・{repeat.first === null
              ? '先手自動'
              : '席' + (repeat.first + 1) + 'が先手'}・{levels[repeat.level]}bot
          </small>
          <button type="button" disabled={busy} onclick={repeatDeal}> 前の配札条件で開始 </button>
        </div>
      {/if}
      <div class="row">
        <label class="check">
          <input type="radio" bind:group={manual} value={false} disabled={busy} />配札番号で配る
        </label>
        <label class="check">
          <input type="radio" bind:group={manual} value={true} disabled={busy} />手札と場を指定
        </label>
      </div>
      <div class="options">
        <label class="field">
          人数<select bind:value={players} disabled={busy}>
            {#each Array(15) as _, i}<option value={i + 2}>{i + 2}人</option>{/each}
          </select>
        </label>
        {#if !manual}<label class="field">
            先手<select bind:value={first} disabled={busy || hasRule(settings, 'diamondStart')}>
              <option value={null}>自動</option>
              {#each Array(players) as _, i}<option value={i}>席{i + 1}</option>{/each}
            </select>
          </label>{/if}
        <label class="field">
          配札番号<input
            required
            disabled={busy}
            type="number"
            inputmode="numeric"
            min="0"
            max="4294967295"
            bind:value={seed}
          />
        </label>
      </div>
      {#if manual}
        {#if copied}
          <small>
            手札、山札、場、手番、革命、ドロー状態をコピーしました。パス済みの席、過去の手順は含みません。
          </small>
        {/if}
        <TrialPosition {settings} bind:players bind:layout {seed} {busy} />
      {/if}
      <label class="check">
        <input type="checkbox" disabled={busy} bind:checked={openHands} />{openHandsLabel}で試す
      </label>
      {#if manual}
        <small class="muted">配札番号は自動入力とbotの手の選択に使います。</small>
        <section class="stack">
          <h2>学習の局面エディタへ</h2>
          <p class="muted">ドロー状態、試す手、未保存のソースは引き継ぎません。</p>
          <button type="button" disabled={busy} onclick={copyToLearning}>
            局面をコピーして開く
          </button>
        </section>
      {:else}
        <p class="muted">
          同じ条件なら配札番号で手札を再現できます。配り方や先手は今回のルールが優先されます。
        </p>
      {/if}
      <div class="row">
        <button class="primary" type="submit" disabled={busy}>
          {manual ? 'この局面で開始' : report ? '配り直す' : '開始する'}
        </button>
        <button
          type="button"
          disabled={busy}
          onclick={() => (seed = crypto.getRandomValues(new Uint32Array(1))[0])}
        >
          番号を変える
        </button>
      </div>
    </form>
  {/if}
  {#if failure}<p role="alert" class="error">{failure}</p>{/if}
  {#if report && room}
    {@const roundReport = report}
    {@const view = room.view}
    <Surface {room} {busy} {send} {spectator} label="試し対局の操作">
      {#if view.finished}
        <div class="spread">
          <h2>
            {'席' + (view.rank[0] + 1)}の勝ち
          </h2>
          <button
            class="primary"
            disabled={busy}
            onclick={() => send('next', { seed: (report!.seed + 1) >>> 0 })}
          >
            次の局へ
          </button>
        </div>
        <details>
          <summary>数譜</summary>
          <pre class="number">{room.score}</pre>
        </details>
      {:else if !spectator}
        <strong>席{view.turn + 1}の手札</strong>
        {#key report}
          <Hand
            {room}
            {busy}
            {send}
            initialAction={initial?.index === length ? initial.action : undefined}
            localHints={() => request<Candidate[]>('hints')}
          />
        {/key}
      {/if}
      {#snippet side()}
        <div class="stack actions">
          <div class="spread">
            <strong class="num">第{roundReport.round}局　{length}手目 / 512</strong>
            <div class="row">
              {#if !view.finished}
                <button disabled={busy} aria-pressed={!!spectator} onclick={spectate}>
                  {spectator ? '手番に戻る' : '観戦者の視点'}
                </button>
              {/if}
              <button
                disabled={busy || !length}
                onclick={() => send('seek', { index: length - 1 })}
              >
                <CornerUpLeft size={16} />1手戻す
              </button>
              {#if furthest > length}
                <button disabled={busy} onclick={() => send('seek', { index: length + 1 })}>
                  <CornerUpRight size={16} />1手進める
                </button>
              {/if}
            </div>
          </div>
          {#if furthest > length}
            <div class="row">
              <button disabled={busy} onclick={() => send('seek', { index: furthest })}>
                {furthest}手目まで進める
              </button>
              <small>ここから別の手を指すと、元の続きは消えます。</small>
            </div>
          {/if}
          {#if !view.finished}
            <div class="row">
              <select aria-label="botの強さ" value={level} onchange={selectLevel} disabled={busy}>
                {#each botLevels(activeSettings) as title, i}
                  <option value={i + 1}>{title}</option>
                {/each}
              </select>
              <button disabled={busy} onclick={() => send('auto', { level, count: 1 })}>
                botで1手
              </button>
              <button disabled={busy} onclick={() => send('auto', { level, count: 10 })}>
                botで10手
              </button>
              {#if !spectator}
                <button disabled={busy} onclick={capture}>この局面を編集</button>
              {/if}
            </div>
          {/if}
          {#if !spectator && (lastPlay >= 0 || inspection)}
            <div class="row">
              {#if lastPlay >= 0}
                <button disabled={busy} onclick={() => inspect(lastPlay)}>
                  直前に出した札の判定
                </button>
              {/if}
              {#if inspection}<button class="link" onclick={() => (inspection = undefined)}>
                  閉じる
                </button>{/if}
            </div>
            {#if inspection}
              {@const result = inspection}
              <section class="judgment stack" bind:this={output}>
                <div class="spread">
                  <strong>
                    {result.rejected ? '出せなかった手' : result.index + 1 + '手目'}　席{result.view
                      .turn + 1}
                  </strong>
                  <strong class="num">
                    {notation(result.action)}　{describeResult(result)}
                  </strong>
                </div>
                {#if result.reason}<small>{result.reason}</small>{/if}
                {#if result.trace?.length}<p>onPlay の実行順　{result.trace.join(' → ')}</p>{/if}
                {#if !result.rejected}<button
                    disabled={busy}
                    onclick={() => send('seek', { index: result.index })}
                  >
                    この手の直前へ
                  </button>{/if}
              </section>
            {/if}
          {/if}
          <section>
            <h2 class="number">手順と配札番号　{roundReport.seed}</h2>
            <div class="stack log">
              {#if roundReport.previous.length}<p>
                  前局の順位　{roundReport.previous.map((i) => '席' + (i + 1)).join('・')}
                </p>{/if}
              <div class="row">
                <button disabled={busy || !length} onclick={() => send('seek', { index: 0 })}>
                  配札直後に戻す
                </button>
                {#if !view.finished && !spectator}
                  <button
                    disabled={busy}
                    onclick={() => send('action', { index: length, action: { type: 'leave' } })}
                  >
                    席{view.turn + 1}を投了させる
                  </button>
                {/if}
              </div>
              {#each (spectator ?? view).log as step, i}
                <div class="step">
                  <span class="num">{i + 1}　席{step.seat + 1}</span>
                  <span class="num fragment" class:error={step.penalty}>{step.text}</span>
                  <div class="row">
                    {#if step.action.type === 'play' && !spectator}
                      <button disabled={busy} onclick={() => inspect(i)}>判定</button>
                    {/if}
                    <button disabled={busy} onclick={() => send('seek', { index: i })}>
                      直前に戻す
                    </button>
                  </div>
                </div>
              {/each}
            </div>
          </section>
        </div>
      {/snippet}
    </Surface>
  {/if}
  <div role="status" class="muted">
    {#if busy}処理中です。{:else}サーバーで試します。接続が切れると終了し、対局記録は保存されません。{/if}
  </div>
</div>

<style>
  .reuse {
    padding-bottom: 12px;
    border-bottom: 2px solid var(--line);
  }
  .reuse small {
    flex: 1 1 200px;
  }
  .judgment {
    gap: 8px;
    background: var(--bg);
    padding: 12px;
    border-radius: var(--radius);
  }
  .step .row {
    justify-content: end;
    max-width: 112px;
    gap: 4px;
  }
  .actions {
    background: var(--surface);
    border-radius: var(--large-radius);
    padding: 16px;
  }
  select {
    width: 100%;
  }
  .options {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 160px), 1fr));
    gap: 16px;
  }
  .step {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: center;
    gap: 12px;
  }
  .log {
    padding-top: 16px;
    max-height: 56dvh;
    overflow: auto;
  }
  pre,
  .fragment {
    overflow: auto;
  }
  summary {
    cursor: pointer;
  }
  h1:focus {
    outline: none;
  }
  button[aria-pressed='true'] {
    color: var(--accent);
    border-color: var(--accent);
  }
</style>
