<script lang="ts">
  import { call, go, online, revision, toast, sound } from '../app'
  import type { Room, Active } from './api'
  import Waiting from './Waiting.svelte'
  import Board from './Board.svelte'
  import Result from './Result.svelte'
  import Review from './Review.svelte'

  export let mode: string
  export let id: string
  export let secret: string

  let room: Room | undefined
  let failure = ''
  let busy = false
  let generation = 0
  let clockOffset = 0
  const overlay = mode === 'overlay'
  const spectator = overlay || mode === 'watch'

  $: if ($online) void load($revision, secret)
  async function load(_revision: number, key: string) {
    const seq = ++generation
    const start = Date.now()
    try {
      const next = await call<Room>('play.room', { id, key, spectator })
      if (seq !== generation) return
      clockOffset = next.now - (start + Date.now()) / 2
      failure = ''
      if (!spectator && next.view && next.me != null && !next.view.finished) {
        if (next.view.turn === next.me && room?.view?.turn !== next.me) sound('turn')
        else if (room?.view && room.view.log.length < next.view.log.length) sound('card')
      }
      if (
        room?.phase === 'playing' &&
        next.me != null &&
        next.view?.rank[0] === next.me &&
        next.view.finished
      )
        sound('win')
      room = next
      if (next.paused && next.me != null && !busy) await send('resume')
    } catch (e) {
      if (seq === generation) failure = (e as Error).message
    }
  }
  async function send(op: string, data: object = {}) {
    if (busy || !$online) return false
    busy = true
    try {
      await call('play.' + op, { id, key: secret, ...data })
      if (op === 'leave' && room?.phase === 'waiting') go('/play')
      else await load($revision, secret)
      return true
    } catch (e) {
      sound('error')
      toast((e as Error).message, true)
      return false
    } finally {
      busy = false
    }
  }
  $: active = room?.view ? (room as Active) : null
</script>

{#if failure}
  <div class="stack">
    <p class="error">{failure}</p>
    <div class="row">
      <button on:click={() => load($revision, secret)}>再読み込み</button><a href="#/play">
        ロビーに戻る
      </a>
    </div>
  </div>
{:else if !room}
  <p class="empty">部屋を確認しています。</p>
{:else if !active}
  {#if overlay}<p class="tag">開始待ち</p>{:else}<Waiting {room} {send} {busy} />{/if}
{:else if active.phase === 'playing' || overlay}
  <Board room={active} {busy} {send} {clockOffset} {overlay} {secret} />
{:else if mode === 'replay'}
  <Review room={active} {secret} />
{:else}
  <Result room={active} {secret} {busy} {send} />
{/if}
