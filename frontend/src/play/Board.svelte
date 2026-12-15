<script lang="ts">
  import { onMount } from 'svelte'
  import type { Active, Send } from './api'
  import { clockLabel } from './api'
  import Chat from './Chat.svelte'
  import Share from './Share.svelte'
  import Stage from './Stage.svelte'
  import Score from './Score.svelte'
  import Hand from './Hand.svelte'

  export let room: Active
  export let clockOffset: number
  export let overlay: boolean
  export let secret: string
  export let busy: boolean
  export let send: Send

  let now = Date.now()
  onMount(() => {
    const interval = window.setInterval(() => (now = Date.now()), 200)
    return () => clearInterval(interval)
  })
  $: me = room.me
  $: playing = me !== null && !room.view.rank.includes(me) && !room.view.left.includes(me)
  $: key = room.config.access === 'private' ? '/' + (room.key || secret) : ''
  $: config = room.config
  $: latest = room.view.log.at(-1)

  async function resign() {
    if (confirm('途中退出すると負けになります。退出しますか？')) await send('leave')
  }
</script>

{#if overlay}
  <Stage
    view={room.view}
    players={room.players}
    {config}
    timer={room.timer}
    now={now + clockOffset}
    delayed={room.delay > 0}
    paused={room.paused}
  />
{:else}
  <div class="stack">
    <div class="spread">
      <div class="row">
        <h1>{me === null ? '観戦 ・ ' : ''}{room.label}</h1>
        {#if room.practice}<span class="tag">指し直し</span>{/if}
        {#if room.tournament}<span class="tag">大会</span>{/if}
        {#if config.ranked}<span class="tag">レート戦</span>{/if}
        {#if !room.official}<span class="tag">改変あり</span>{/if}
        {#if room.round > 1}<small>第{room.round}局</small>{/if}
      </div>
      <small class="muted">{clockLabel(config.clock)}</small>
    </div>
    <div class="layout">
      <div class="stack">
        <Stage
          view={room.view}
          players={room.players}
          {config}
          {me}
          timer={room.timer}
          now={now + clockOffset}
          delayed={room.delay > 0}
          paused={room.paused}
        />
        {#if playing}
          {#if latest?.penalty && latest.seat === me}
            <div class="error" role="alert">
              誤宣言で{latest.drawn.length}枚引きました。札を選び直してください。
            </div>
          {/if}
          <Hand {room} {send} {busy} />
        {:else if me !== null}
          <p>
            {room.view.left.includes(me) ? '途中退出しました。' : '上がりました。'} 残りの人の対局を観戦できます。
          </p>
        {:else if room.delay}
          <small class="muted">この対局は公平のため2手遅らせて配信しています。</small>
        {/if}
      </div>
      <aside class="stack">
        <Score {room} />
        {#if room.chat}<Chat {send} {busy} messages={room.chat} />{/if}
        <details>
          <summary>観戦・配信リンク</summary>
          <div class="links stack">
            <Share path={'/watch/' + room.id + key} label="観戦リンク" />
            <Share path={'/overlay/' + room.id + key} label="配信用リンク" />
            <a href={'#/overlay/' + room.id + key} target="_blank" rel="noopener">
              配信用画面を開く
            </a>
          </div>
        </details>
        <div class="spread">
          <a href="#/play">ロビーに戻る</a>
          {#if playing}<button disabled={busy} on:click={resign} class="danger">
              途中退出
            </button>{/if}
        </div>
      </aside>
    </div>
  </div>
{/if}

<style>
  .layout {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(240px, 26%);
    align-items: start;
    gap: 24px;
  }
  aside {
    gap: 24px;
    font-size: var(--sm);
  }
  .links {
    margin-top: 12px;
    gap: 8px;
  }
  @media (max-width: 767px) {
    .layout {
      grid-template-columns: minmax(0, 1fr);
    }
    h1 {
      font-size: var(--lg);
    }
  }
</style>
