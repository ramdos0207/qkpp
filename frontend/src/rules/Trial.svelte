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
  import { onMount, tick } from 'svelte'
  import { ArrowLeft, CornerUpLeft, CornerUpRight } from 'lucide-svelte'
  import { levels, type Active, type Send } from '../play/api'
  import { localTable } from '../play/local'
  import { seating } from '../play/setup'
  import { editPosition } from '../numbers/api'
  import Hand from '../play/Hand.svelte'
  import Surface from '../play/Surface.svelte'
  import {
    presetLabel,
    hasRule,
    type View,
    type Settings,
    type Candidate,
    type Review,
    type Action,
  } from './types'
  import { declaration, describeResult, type Result, type Scenario } from './samples'
  import { fromGame } from './from-game'
  import Trace from './Trace.svelte'
  import { prepareLayout, currentLayout, openPosition } from './trial-position'
  import TrialPosition from './TrialPosition.svelte'
  import type { RecordTrial } from './launch'
  import type { Follow, FollowResult } from './replay-trial'
  import type { BotView } from './bot-series'

  export let settings: Settings
  export let name: string
  export let seats = 2
  export let entry: Scenario | undefined = undefined
  export let autoStart = false
  export let close: () => void
  export let paused = false
  export let match: RecordTrial | undefined = undefined
  export let until = 0
  export let bots: BotView | undefined = undefined
  export let previousDeal: TrialDeal | undefined = undefined
  export let addCase: ((sample: Scenario, players: number) => void) | undefined = undefined

  interface Report {
    view: View
    previous: number[]
    round: number
    length?: number
    seed: number
    score: string
  }
  let worker: Worker | undefined
  let timer: ReturnType<typeof setTimeout> | undefined
  let report: Report | undefined
  let spectator: View | undefined
  let players = seats
  let seed = 57
  let first: number | null = null
  let level = 3
  let rememberLevel = false
  let openHands = settings.openHands
  let activeSettings = settings
  let busy = false
  let failure = ''
  let header: HTMLElement
  let options = true
  let manual = !!entry
  let layout = prepareLayout(settings, players, seed)
  let initial: { index: number; action: Action } | undefined
  let copied = false
  let inspection:
    (Result & { view: View; index: number; action: Action; rejected: boolean }) | undefined
  let output: HTMLElement
  let recorded = false
  let difference = ''
  let divergence: number | undefined
  let following = false
  let stopping = false
  let verified = 0
  let reproducing = false
  let progress = 0
  let interrupt = false
  $: trialStep = match?.steps[divergence ?? length]
  $: example =
    inspection &&
    fromGame(inspection.view, inspection.view.log, inspection.index, [inspection.action])[0]
  $: room = report ? makeRoom(report, activeSettings) : undefined
  $: length = room?.view.log.length ?? 0
  $: lastPlay = room?.view.log.map((m) => m.action.type).lastIndexOf('play') ?? -1
  $: furthest = report?.length ?? length
  $: if (first !== null && first >= players) first = null
  $: repeat = previousDeal ? adaptDeal(previousDeal, settings) : undefined

  function adaptDeal(deal: TrialDeal, config: Settings) {
    const count = seating(config, deal.players, [], 16).seats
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
    if (bots) {
      void openBots(bots)
    } else if (match) {
      void restartRecord(until)
    } else if (entry) {
      try {
        layout = prepareLayout(settings, players, seed, entry)
        void startManual()
      } catch (e) {
        failure = (e as Error).message
      }
    } else if (autoStart) start()
    return destroy
  })
  function destroy() {
    interrupt = true
    clearTimeout(timer)
    worker?.terminate()
    worker = undefined
  }
  function request<T>(op: string, fields: object = {}): Promise<T> {
    if (busy) return Promise.reject(new Error('処理中です。少しお待ちください。'))
    busy = true
    failure = ''
    const response = new Promise<T>((resolve, reject) => {
      worker ??= new Worker(new URL('./trial.worker.ts', import.meta.url), { type: 'module' })
      function abort(message: string) {
        destroy()
        report = undefined
        spectator = undefined
        options = true
        reject(new Error(message))
      }
      timer = setTimeout(
        () => abort('処理時間を超えました。設定や手数を減らして開始してください。'),
        15000,
      )
      worker.onerror = () => abort('対局エンジンを起動できません。再読み込みしてお試しください。')
      worker.onmessage = ({ data }) => {
        if (data.error) reject(new Error(data.error))
        else resolve(data.data)
      }
      worker.postMessage({ op, ...fields })
    })
    return response.finally(() => {
      clearTimeout(timer)
      busy = false
    })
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
  async function openBots(run: BotView) {
    seed = run.seed
    players = run.seats
    level = run.level
    options = false
    reproducing = true
    try {
      let state = await request<Report>('start', { settings, players, seed, first: null })
      while (!interrupt && !state.view.finished && state.view.log.length < run.length) {
        const before = state.view.log.length
        state = await request<Report>('auto', { level, count: Math.min(4, run.length - before) })
        progress = state.view.log.length
        if (progress === before) break
      }
      if (!interrupt && state.view.log.length === run.length) {
        if (run.cursor < run.length) state = await request<Report>('seek', { index: run.cursor })
      } else if (!interrupt)
        failure = '同じ手数まで進められなかったため、再現できた位置で止めました。'
      report = state
      previousDeal = { players, level, first: null, seed }
      rememberLevel = true
    } catch (e) {
      failure = (e as Error).message
      options = true
    } finally {
      reproducing = false
    }
  }
  // Only a finished game's initial deal is transferred. Apply the recorded
  // actions afresh, with the active rules, in bounded worker requests.
  async function restartRecord(end = 0) {
    if (!match || busy || following) return
    try {
      const cfg = { ...settings, openHands }
      const first = await request<Report>('position', { settings: cfg, seed: 57, ...match.initial })
      recorded = true
      activeSettings = cfg
      report = first
      spectator = undefined
      options = false
      rememberLevel = false
      initial = undefined
      inspection = undefined
      difference = ''
      divergence = undefined
      verified = 0
      if (end) await follow(end)
    } catch (e) {
      failure = (e as Error).message
    }
  }
  async function follow(end: number) {
    if (!match || !report || busy || following || !recorded) return
    following = true
    stopping = false
    difference = ''
    divergence = undefined
    inspection = undefined
    spectator = undefined
    try {
      const source = match
      let at = report.view.log.length
      while (!stopping && at < end && at < source.steps.length) {
        const steps = source.steps.slice(at, Math.min(end, at + 32))
        const next = source.steps[at + steps.length]
        const finished = source.complete && !next
        const payload: Follow = {
          index: at,
          steps,
          finished,
          nextSeat: next?.action.type === 'leave' ? undefined : next?.seat,
          rank: finished ? source.rank : undefined,
        }
        const result = await request<FollowResult>('follow', payload)
        if (result.report) report = result.report
        at += result.done
        if (result.reason) {
          difference = result.reason
          divergence = result.divergence
          verified = result.divergence ?? at
          break
        }
        verified = at
        if (!result.done) break
      }
    } catch (e) {
      failure = (e as Error).message
    } finally {
      following = false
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
      if (op !== 'seek') recorded = false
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
      recorded = false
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
      editPosition({ settings: cfg, hands, deck, field, turn, revolution })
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
</script>

{#if !paused}
  <div class="page">
    <div class="spread">
      <div class="row">
        <h1 bind:this={header} tabindex="-1">試し対局</h1>
        <strong class="muted">{name || presetLabel(settings)}</strong>
      </div>
      <div class="row">
        {#if report}
          <button disabled={busy} aria-expanded={options} on:click={() => (options = !options)}>
            配札の設定
          </button>
        {/if}
        <button disabled={busy} on:click={close}><ArrowLeft size={16} />編集に戻る</button>
      </div>
    </div>
    {#if bots && reproducing}
      <div class="spread panel">
        <b>配札 {bots.seed}　{progress} / {bots.length}手を再現中</b>
        <button disabled={interrupt} on:click={() => (interrupt = true)}>ここで止める</button>
      </div>
    {/if}
    {#if match && (!recorded || !report)}
      <div class="spread panel">
        <b>本譜　{match.steps.length}手</b>
        <div class="row">
          <button disabled={busy} on:click={() => restartRecord()}>本譜の配札に戻す</button>
          <button disabled={busy} on:click={() => restartRecord(match!.steps.length)}>
            最初の違いまで再現
          </button>
        </div>
      </div>
    {/if}
    {#if options}
      <form class="panel stack" on:submit|preventDefault={start}>
        {#if !report && !manual && repeat}
          <div class="spread reuse">
            <small>
              配札番号{repeat.seed}・{repeat.players}人・{repeat.first === null
                ? '先手自動'
                : '席' + (repeat.first + 1) + 'が先手'}・{levels[repeat.level]}bot
              {#if repeat.players !== previousDeal?.players}（チーム戦は4人）{/if}
            </small>
            <button type="button" disabled={busy} on:click={repeatDeal}>
              前の配札条件で開始
            </button>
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
              手札、山札、場、手番、革命、ドロー状態をコピーしました。パス、逆回りの変更、過去の手順は含みません。
            </small>
          {/if}
          <TrialPosition {settings} bind:players bind:layout {seed} {busy} />
        {/if}
        <label class="check">
          <input type="checkbox" disabled={busy} bind:checked={openHands} />オープン戦として試す
        </label>
        {#if manual}
          <small class="muted">
            配札番号は自動入力とbotの手の選択に使います。指定した手番から始めます。
          </small>
          <details>
            <summary>学習の局面エディタへ</summary>
            <p class="muted">
              札の配置・手番・革命・ルール設定をコピーして移動します。ドロー状態、試す手、未保存のソースは引き継ぎません。
            </p>
            <button type="button" disabled={busy} on:click={copyToLearning}>
              局面をコピーして開く
            </button>
          </details>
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
            on:click={() => (seed = crypto.getRandomValues(new Uint32Array(1))[0])}
          >
            番号を変える
          </button>
        </div>
      </form>
    {/if}
    {#if failure}<p role="alert" class="error">{failure}</p>{/if}
    {#if match && recorded && report}
      <div class="panel stack follow">
        <div class="spread">
          <strong>本譜をたどる　{length} / {match.steps.length}手</strong>
          {#if following}
            <button on:click={() => (stopping = true)} disabled={stopping}>
              {stopping ? '停止中…' : 'ここで止める'}
            </button>
          {:else if length > 0}
            <button class="link" disabled={busy} on:click={() => restartRecord()}>
              配札からやり直す
            </button>
          {/if}
        </div>
        {#if !spectator}
          {#if difference}
            <div role="status">
              <strong class="accent">{difference}</strong>
              {#if trialStep}<p class="num">本譜　{trialStep.text}</p>{/if}
            </div>
            <div class="row">
              {#if divergence != null && length !== divergence}
                <button disabled={busy} on:click={() => send('seek', { index: divergence })}>
                  違いが出た手の直前へ
                </button>
              {/if}
              {#if divergence != null && trialStep?.action.type === 'play' && length >= divergence}
                <button
                  disabled={busy}
                  on:click={() =>
                    inspect(divergence!, length === divergence ? trialStep?.action : undefined)}
                >
                  この手の判定を調べる
                </button>
              {/if}
            </div>
          {:else if length === match.steps.length}
            <strong class="accent" role="status">
              {match.complete
                ? '終局まで'
                : '先頭512手で'}、比較した手の結果に違いはありませんでした。
            </strong>
          {:else if trialStep}
            <p class="num">次の手　席{trialStep.seat + 1}　{trialStep.text}</p>
          {/if}
          {#if !following && length <= verified && length < match.steps.length && !report.view.finished}
            <div class="row">
              <button disabled={busy} on:click={() => follow(length + 1)}>本譜を1手進める</button>
              {#if length < match.cursor && match.cursor < match.steps.length}
                <button disabled={busy} on:click={() => follow(match!.cursor)}>
                  {match.cursor}手目まで
                </button>
              {/if}
              <button disabled={busy} on:click={() => follow(match!.steps.length)}>
                違いが出るまで進める
              </button>
            </div>
          {/if}
        {/if}
        <small>
          {#if report.view.finished}手順を戻すと別の手を試せます。{:else}手札から別の手も試せます。{/if}
          最初の配札と山札を固定します。前局の順位と伏せ札の内訳は比較しません。シャッフルで補充すると同じルールでも札順が変わります。
        </small>
      </div>
    {/if}
    {#if report && room}
      {@const view = room.view}
      <Surface {room} {busy} {send} {spectator} label="試し対局の操作">
        {#if view.finished}
          <div class="spread">
            <h2>
              {view.team ? (view.rank[0] % 2 ? 'B' : 'A') + '組' : '席' + (view.rank[0] + 1)}の勝ち
            </h2>
            <button
              class="primary"
              disabled={busy}
              on:click={() => send('next', { seed: (report!.seed + 1) >>> 0 })}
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
        <div class="stack actions" slot="side">
          <div class="spread">
            <strong class="num">第{report.round}局　{length}手目 / 512</strong>
            <div class="row">
              {#if !view.finished}
                <button disabled={busy} aria-pressed={!!spectator} on:click={spectate}>
                  {spectator ? '手番に戻る' : '観戦者の視点'}
                </button>
              {/if}
              <button
                disabled={busy || !length}
                on:click={() => send('seek', { index: length - 1 })}
              >
                <CornerUpLeft size={16} />1手戻す
              </button>
              {#if furthest > length}
                <button disabled={busy} on:click={() => send('seek', { index: length + 1 })}>
                  <CornerUpRight size={16} />1手進める
                </button>
              {/if}
            </div>
          </div>
          {#if furthest > length}
            <div class="row">
              <button disabled={busy} on:click={() => send('seek', { index: furthest })}>
                {furthest}手目まで進める
              </button>
              <small>ここから別の手を指すと、元の続きは消えます。</small>
            </div>
          {/if}
          {#if !view.finished}
            <div class="row">
              <select aria-label="botの強さ" value={level} on:change={selectLevel} disabled={busy}>
                {#each levels.slice(1) as title, i}<option value={i + 1}>{title}</option>{/each}
              </select>
              <button disabled={busy} on:click={() => send('auto', { level, count: 1 })}>
                botで1手
              </button>
              <button disabled={busy} on:click={() => send('auto', { level, count: 10 })}>
                botで10手
              </button>
              {#if !spectator}
                <button disabled={busy} on:click={capture}>この局面を編集</button>
              {/if}
            </div>
          {/if}
          {#if !spectator && (lastPlay >= 0 || inspection)}
            <div class="row">
              {#if lastPlay >= 0}
                <button disabled={busy} on:click={() => inspect(lastPlay)}>
                  直近の出し札の判定
                </button>
              {/if}
              {#if inspection}<button class="link" on:click={() => (inspection = undefined)}>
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
                    {example?.play || result.action.cards?.join('')}　{describeResult(result)}
                  </strong>
                </div>
                {#if result.reason}<small>{result.reason}</small>{/if}
                {#if result.trace}
                  <Trace expanded steps={result.trace} modules={activeSettings.modules} />
                {/if}
                {#if addCase && example}
                  <div>
                    <button
                      disabled={busy}
                      on:click={() =>
                        example &&
                        addCase?.(
                          { ...example, expect: '=' + describeResult(result) },
                          view.hands.length,
                        )}
                    >
                      この手を局面比較に追加
                    </button>
                  </div>
                  <small>
                    今の判定を期待値にします。比較用に出し札、場、手番の手札枚数と直近8手をコピーします。ほかの手札枚数やパス状況によって結果が変わることがあります。
                  </small>
                {/if}
                {#if !result.rejected}<button
                    disabled={busy}
                    on:click={() => send('seek', { index: result.index })}
                  >
                    この手の直前へ
                  </button>{/if}
              </section>
            {/if}
          {/if}
          <details>
            <summary class="number">手順と配札番号　{report.seed}</summary>
            <div class="stack log">
              {#if report.previous.length}<p>
                  前局の順位　{report.previous.map((i) => '席' + (i + 1)).join('・')}
                </p>{/if}
              <div class="row">
                <button disabled={busy || !length} on:click={() => send('seek', { index: 0 })}>
                  配札直後に戻す
                </button>
                {#if !view.finished && !spectator}
                  <button
                    disabled={busy}
                    on:click={() => send('action', { index: length, action: { type: 'leave' } })}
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
                      <button disabled={busy} on:click={() => inspect(i)}>判定</button>
                    {/if}
                    <button disabled={busy} on:click={() => send('seek', { index: i })}>
                      直前に戻す
                    </button>
                  </div>
                </div>
              {/each}
            </div>
          </details>
        </div>
      </Surface>
    {/if}
    <div role="status" class="muted">
      {#if busy}処理中です。{:else}この端末だけで動作します。対局記録は保存されません。{/if}
    </div>
  </div>
{/if}

<style>
  .follow {
    gap: 8px;
  }
  .reuse {
    padding-bottom: 12px;
    border-bottom: 1px solid var(--line);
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
