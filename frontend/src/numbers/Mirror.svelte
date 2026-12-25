<script lang="ts">
  import { onMount } from 'svelte'
  import { call, online, route } from '../app'
  import { audiences, readingFor } from './live-screen'
  import Reading from './Reading.svelte'
  import { type Frame, clock, times, validate } from './board'
  let frame = $state<Frame>()
  let elapsed = $state(0)
  let updated = 0
  let view = $state<HTMLElement>()!
  let error = $state('')
  let refreshing = false
  let closed = false
  const places = $derived(frame?.score?.places ?? [])
  const complete = $derived(!!frame && places.length === frame.values.length - 1)
  async function refresh() {
    if (!$online || refreshing || closed || $route[2]?.startsWith('local-')) return
    refreshing = true
    try {
      const data = await call<{ frame: Frame; age: number }>('math.screen', { key: $route[2] })
      if (closed) return
      if (!validate(data.frame))
        throw new Error('ミラーの表示データが不正です。卓で共有をやり直してください。')
      frame = data.frame
      updated = performance.now() - data.age
      elapsed = data.age
      error = ''
    } catch (e) {
      if (closed) return
      if ($online) frame = undefined
      error = (e as Error).message
    } finally {
      refreshing = false
    }
  }
  onMount(() => {
    const local = new BroadcastChannel('qk-screen-' + $route[2])
    local.onmessage = (e) => {
      if (e.data === 'closed') {
        closed = true
        frame = undefined
        error = '卓で共有を停止しました。もう一度見るには新しいリンクを開いてください。'
        return
      }
      if (closed || !validate(e.data)) return
      frame = e.data
      updated = performance.now()
      elapsed = 0
      error = ''
    }
    local.postMessage('request')
    void refresh()
    const task = window.setInterval(refresh, 1000)
    const clockTick = window.setInterval(() => (elapsed = performance.now() - updated), 200)
    return () => {
      clearInterval(task)
      clearInterval(clockTick)
      local.close()
    }
  })
  async function full() {
    if (document.fullscreenElement) {
      await document.exitFullscreen()
      return
    }
    await view
      .requestFullscreen()
      .catch(() => (error = '全画面にできません。ブラウザの設定をご確認ください。'))
  }
</script>

<section class="page mirror" bind:this={view}>
  <div class="spread">
    <div class="row">
      <h1>対局支援</h1>
      {#if frame?.audience}<strong>{audiences[frame.audience]}</strong>{/if}
    </div>
    {#if document.fullscreenEnabled}<button onclick={full}>全画面を切り替え</button>{/if}
  </div>
  {#if frame}
    <div class="row">
      {#each times(frame, elapsed) as t, i}
        <span class:active={!complete && frame.seat === i} class="num">
          {i + 1}席　{places.includes(i)
            ? places.indexOf(i) + 1 + '位'
            : complete
              ? frame.values.length + '位'
              : clock(t)}
        </span>
      {/each}
    </div>
    {#if frame.score}
      <div class="row state">
        {#if complete}<strong>終局</strong>
        {:else}
          {#if frame.score.revolution}<strong class="accent">革命中</strong>{/if}
          <strong class="number">
            {frame.score.count
              ? '場　' + frame.score.value + '（' + frame.score.count + '枚）'
              : '場は空です。'}
          </strong>
        {/if}
      </div>
    {/if}
    <Reading value={readingFor(frame.reading, frame.audience !== 'players')} />
    {#if frame.audience === 'analysis'}
      {#if frame.analysis && (!$online || elapsed > 30000)}
        <p role="status">分析の更新が止まっています。卓との接続を確認してください。</p>
      {:else if frame.analysis}
        <section class="stack">
          <h2>推定勝率</h2>
          <div class="row">
            {#each frame.analysis.rates as rate, i}
              <strong class="num">{i + 1}席　{rate.toFixed(1)}%</strong>
            {/each}
          </div>
          <h2>{frame.seat + 1}席の候補手</h2>
          <div class="row">
            {#each frame.analysis.moves as move}
              <strong class="number">{move}</strong>
            {:else}
              <span>候補手はありません。</span>
            {/each}
          </div>
          <small>標準ルールと記録済みの手順に基づく目安です。未知の山札は含みません。</small>
        </section>
      {:else if frame.status}
        <p role="status">{frame.status}</p>
      {/if}
    {/if}
    {#if frame.audience !== 'players' && frame.recent?.length}
      <section class="stack">
        <h2>直近の手</h2>
        {#each frame.recent as move}<p class="number">{move}</p>{/each}
      </section>
    {/if}
  {:else if !error}
    <p>卓からの表示を待っています。</p>
  {/if}
  {#if error}<p role="alert" class="error">{error}</p>{/if}
</section>

<style>
  .mirror:fullscreen {
    background: var(--bg);
    padding: 32px;
    overflow: auto;
  }
  .mirror :global(.reading) {
    min-height: 32vh;
  }
  .num {
    padding: 8px 16px;
    border-radius: var(--radius);
    font-size: var(--xl);
    font-weight: 700;
    background: var(--surface);
  }
  .active {
    background: var(--accent-fill);
    color: var(--on-accent);
  }
  .state {
    font-size: var(--lg);
  }
  .mirror:fullscreen :global(.reading) {
    flex: 1;
  }
</style>
