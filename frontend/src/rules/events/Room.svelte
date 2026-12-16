<script lang="ts">
  import { onMount } from 'svelte'
  import { me, call, go, toast } from '../../app'
  import type { Room, Send } from '../../play/api'
  import type { Form, EventView } from './types'
  import Board from './Board.svelte'
  export let room: Room
  export let send: Send
  export let busy: boolean
  export let spectator: boolean
  export let secret: string
  export let clockOffset: number
  let draft: EventView | undefined
  let replay: EventView | undefined
  let pending = false
  let now = Date.now()
  onMount(() => {
    const t = setInterval(() => (now = Date.now()), 500)
    return () => clearInterval(t)
  })
  $: host = room.host === $me.id
  $: view =
    replay ?? (draft && draft.revision === room.eventView?.revision ? draft : room.eventView)
  async function seek(replayIndex: number) {
    if (replayIndex === room.eventView?.revision) {
      replay = undefined
      return
    }
    pending = true
    try {
      replay = (await call<Room>('play.room', { id: room.id, key: secret, spectator, replayIndex }))
        .eventView
    } catch (e) {
      toast((e as Error).message, true)
    } finally {
      pending = false
    }
  }
  $: link =
    location.origin +
    location.pathname +
    '#/room/' +
    room.id +
    (room.config.access === 'private' ? '/' + room.key : '')
  async function preview(form: Form) {
    pending = true
    try {
      draft = (await call<Room>('play.room', { id: room.id, key: secret, spectator, form }))
        .eventView
    } catch (e) {
      toast((e as Error).message, true)
    } finally {
      pending = false
    }
  }
  async function act(action: Form) {
    if (await send('action', { index: view?.revision, action })) draft = undefined
  }
  async function again() {
    try {
      go('/room/' + (await call<{ id: string }>('play.rematch', { id: room.id })).id)
    } catch (e) {
      toast((e as Error).message, true)
    }
  }
</script>

<div class="page stack">
  <div class="spread">
    <h1>{room.label}</h1>
    <a href="#/play">ロビーへ</a>
  </div>
  {#if view}
    {#if room.paused}<button disabled={busy || room.me == null} on:click={() => send('resume')}>
        再開する
      </button>
    {:else if room.timer?.deadline}<strong class="num">
        残り{Math.max(0, Math.ceil((room.timer.deadline - now - clockOffset) / 1000))}秒
      </strong>{/if}
    {#if room.phase === 'finished' && room.eventView}
      {@const last = room.eventView.revision}
      {@const first = room.eventView.replayFrom ?? last}
      <div class="row">
        <button disabled={pending || view.revision <= first} on:click={() => seek(first)}>
          最初へ
        </button>
        <button
          disabled={pending || view.revision <= first}
          on:click={() => seek(view!.revision - 1)}
        >
          1手戻す
        </button>
        <span class="num">{view.revision} / {last}手</span>
        <button
          disabled={pending || view.revision >= last}
          on:click={() => seek(view!.revision + 1)}
        >
          1手進める
        </button>
        <button disabled={pending || !replay} on:click={() => seek(last)}>終局へ</button>
      </div>
    {/if}
    {#key view.revision}
      <Board {view} seat={room.me ?? -1} busy={busy || pending || room.paused} {preview} {act} />
    {/key}
    {#if room.me != null}
      {#if room.phase === 'finished'}
        {#if !room.eventView?.seriesFinished}<button disabled={busy} on:click={again}>
            次の局へ
          </button>{/if}
      {:else if view.players[room.me].active}
        <button
          disabled={busy}
          on:click={() =>
            confirm('投了して退出しますか？') && send('leave', { expectedPhase: 'playing' })}
        >
          投了する
        </button>
      {/if}
    {/if}
  {:else}
    <h2>待合室</h2>
    {#each room.players as player}<div>
        {player.name}　{player.ready ? '準備完了' : '準備中'}
      </div>{/each}
    <div class="row">
      {#if room.me == null}
        {#if !spectator}<button class="primary" disabled={busy} on:click={() => send('join')}>
            参加する
          </button>{/if}
      {:else}
        <button
          disabled={busy}
          on:click={() => send('ready', { ready: !room.players[room.me!].ready })}
        >
          {room.players[room.me].ready ? '準備を取り消す' : '準備完了'}
        </button>
        {#if host}<button
            class="primary"
            disabled={busy || room.players.length < 2 || !room.players.every((p) => p.ready)}
            on:click={() => send('start')}
          >
            対局を始める
          </button>{/if}
        <button disabled={busy} on:click={() => send('leave', { expectedPhase: 'waiting' })}>
          退室する
        </button>
      {/if}
    </div>
    {#if room.me != null}<label class="field">
        招待リンク<input readonly value={link} on:focus={(e) => e.currentTarget.select()} />
      </label>{/if}
  {/if}
</div>
