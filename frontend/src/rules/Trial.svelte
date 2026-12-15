<script lang="ts">
  import { onMount } from 'svelte'
  import { ArrowLeft, CornerUpLeft } from 'lucide-svelte'
  import { levels, type Active, type Player, type Send } from '../play/api'
  import Hand from '../play/Hand.svelte'
  import Stage from '../play/Stage.svelte'
  import { presets, type View, type Settings, type Candidate } from './types'

  export let settings: Settings
  export let name: string
  export let seats = 2
  export let close: () => void

  interface Report {
    view: View
    previous: number[]
    round: number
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
  let openHands = settings.openHands
  let activeSettings = settings
  let busy = false
  let failure = ''
  let header: HTMLElement
  let options = true
  $: room = report ? makeRoom(report, activeSettings) : undefined
  $: length = room?.view.log.length ?? 0
  $: if (first !== null && first >= players) first = null

  onMount(() => {
    header.focus()
    return destroy
  })
  function destroy() {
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
  const send: Send = async (op, data) => {
    try {
      const next = await request<Report>(op, data)
      if (op === 'start') {
        activeSettings = { ...settings, openHands }
        options = false
      }
      if (op === 'next') seed = next.seed
      report = next
      spectator = undefined
      return true
    } catch (e) {
      failure = (e as Error).message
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
    void send('start', { settings: { ...settings, openHands }, players, seed, first })
  }
  function makeRoom(data: Report, cfg: Settings): Active {
    const players = data.view.hands.map((_, i): Player => ({
      name: '席' + (i + 1),
      uid: String(i),
      guest: true,
      level: 0,
      ready: true,
      wins: 0,
      handle: '',
      icon: '',
    }))
    return {
      id: 'local',
      host: '',
      now: 0,
      me: data.view.turn,
      players,
      config: {
        title: name,
        capacity: players.length,
        access: 'private',
        club: '',
        first: null,
        ranked: false,
        settings: cfg,
        clock: { mode: 'none', seconds: 60, increment: 0 },
      },
      phase: data.view.finished ? 'finished' : 'playing',
      setupRevision: 0,
      official: false,
      label: name,
      tournament: false,
      practice: true,
      practiceFrom: 0,
      previous: data.previous,
      round: data.round,
      rematch: null,
      delay: 0,
      paused: false,
      view: data.view,
      score: data.score,
    }
  }
</script>

<div class="page">
  <div class="spread">
    <div class="row">
      <h1 bind:this={header} tabindex="-1">試し対局</h1>
      <strong class="muted">{name || presets[settings.preset]}</strong>
    </div>
    <div class="row">
      {#if report}
        <button disabled={busy} aria-expanded={options} on:click={() => (options = !options)}>
          配札の設定
        </button>
      {/if}
      <button on:click={close}><ArrowLeft size={16} />編集に戻る</button>
    </div>
  </div>
  {#if options}
    <form class="panel stack" on:submit|preventDefault={start}>
      <div class="options">
        <label class="field">
          人数<select bind:value={players} disabled={busy}>
            {#each Array(15) as _, i}<option value={i + 2}>{i + 2}人</option>{/each}
          </select>
        </label>
        <label class="field">
          先手<select bind:value={first} disabled={busy || settings.preset === 'classic'}>
            <option value={null}>自動</option>
            {#each Array(players) as _, i}<option value={i}>席{i + 1}</option>{/each}
          </select>
        </label>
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
      <label class="check">
        <input type="checkbox" disabled={busy} bind:checked={openHands} />オープン戦として試す
      </label>
      <p class="muted">同じ配札番号で局面を再現できます。先手はルールの指定が優先されます。</p>
      <div class="row">
        <button class="primary" type="submit" disabled={busy}>
          {report ? '配り直す' : '開始する'}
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
  {#if report && room}
    {@const view = room.view}
    <div class="table">
      <div class="stack">
        <Stage
          view={spectator ?? view}
          players={room.players}
          config={room.config}
          me={spectator ? null : room.me}
        />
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
            <Hand {room} {busy} {send} localHints={() => request<Candidate[]>('hints')} />
          {/key}
        {/if}
      </div>
      <aside class="stack" aria-label="試し対局の操作">
        <div class="spread">
          <strong class="num">第{report.round}局　{length}手目 / 512</strong>
          <div class="row">
            {#if !view.finished}
              <button disabled={busy} aria-pressed={!!spectator} on:click={spectate}>
                {spectator ? '手番に戻る' : '観戦者の視点'}
              </button>
            {/if}
            <button disabled={busy || !length} on:click={() => send('seek', { index: length - 1 })}>
              <CornerUpLeft size={16} />1手戻す
            </button>
          </div>
        </div>
        {#if !view.finished}
          <div class="row">
            <select aria-label="botの強さ" bind:value={level} disabled={busy}>
              {#each levels.slice(1) as title, i}<option value={i + 1}>{title}</option>{/each}
            </select>
            <button disabled={busy} on:click={() => send('auto', { level, count: 1 })}>
              botで1手
            </button>
            <button disabled={busy} on:click={() => send('auto', { level, count: 10 })}>
              botで10手
            </button>
          </div>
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
                <button disabled={busy} on:click={() => send('seek', { index: i })}>
                  直前に戻す
                </button>
              </div>
            {/each}
          </div>
        </details>
      </aside>
    </div>
  {/if}
  <div role="status" class="muted">
    {#if busy}処理中です。{:else}この端末だけで動作します。対局記録は保存されません。{/if}
  </div>
</div>

<style>
  .table {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(280px, 28%);
    align-items: start;
    gap: 24px;
  }
  aside {
    background: var(--surface);
    border-radius: var(--large-radius);
    padding: 16px;
  }
  select {
    width: 100%;
  }
  @media (max-width: 767px) {
    .table {
      grid-template-columns: minmax(0, 1fr);
      gap: 16px;
    }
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
