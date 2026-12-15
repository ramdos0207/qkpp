<script lang="ts">
  import { onMount } from 'svelte'
  import { call, online, route } from '../app'
  import Reading from './Reading.svelte'
  import { type Frame, clock, times, validate } from './board'
  let frame: Frame | undefined
  let elapsed = 0
  let updated = 0
  let view: HTMLElement
  let error = ''
  let refreshing = false
  let closed = false
  $: places = frame?.score?.places ?? []
  $: complete = !!frame && places.length === frame.values.length - 1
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
    <h1>対局支援</h1>
    {#if document.fullscreenEnabled}<button on:click={full}>全画面を切り替え</button>{/if}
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
    <Reading value={frame.reading} />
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
    min-height: 50vh;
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
