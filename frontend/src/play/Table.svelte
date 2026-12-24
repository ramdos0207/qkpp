<script lang="ts">
  import { onDestroy } from 'svelte'
  import { call, go, online, prefs, quietNow, tableRevision, toast, sound } from '../app'
  import { roomEnabled, type Room, type Active } from './api'
  import { queueRefresh } from './refresh'
  import ClockWarning from './ClockWarning.svelte'
  import Waiting from './Waiting.svelte'
  import EventRoom from '../rules/events/Room.svelte'
  import Result from './Result.svelte'
  import Review from './Review.svelte'
  import { setupStreamDisplay } from './StreamLinks.svelte'

  export let mode: string
  export let id: string
  export let secret: string

  setupStreamDisplay()

  let room: Room | undefined
  let failure = ''
  let busy = false
  let generation = 0
  let synchronized = false
  const queue = queueRefresh(fetchTable)
  const load = queue.load
  onDestroy(queue.stop)
  let clockOffset = 0
  const overlay = mode === 'overlay'
  const spectator = overlay || mode === 'watch'

  $: syncing = !$online || !synchronized
  $: locked = busy || syncing
  $: if ($online) void load($tableRevision)
  else invalidate()

  // A reply already in flight when a phone sleeps can describe a previous
  // turn or an old audience. Wait for a read started *after* waking up.
  function invalidate() {
    generation++
    synchronized = false
  }
  function refreshOnReturn() {
    if (document.hidden) return
    invalidate()
    if ($online) void load()
  }
  function desktopTurn() {
    if (
      !$prefs.desktop ||
      quietNow($prefs) ||
      !document.hidden ||
      !('Notification' in window) ||
      Notification.permission !== 'granted'
    )
      return
    try {
      const n = new Notification('QK++', {
        body: 'あなたの手番です。',
        icon: '/icon.svg',
        tag: 'turn-' + id,
      })
      n.onclick = () => window.focus()
    } catch {
      /* Some browsers require a notification worker. */
    }
  }
  async function fetchTable() {
    if (!$online) return
    const request = generation
    const start = Date.now()
    try {
      const next = await call<Room>('play.room', { id, key: secret, spectator })
      if (!queue.active || !$online || request !== generation) return
      if (!roomEnabled(next)) {
        room = undefined
        failure = '部屋が見つかりません。ロビーから部屋を選んでください。'
        return
      }
      clockOffset = next.now - (start + Date.now()) / 2
      failure = ''
      // Every table is played on the event view. A finished standard table
      // also carries the score sheet for the result and review pages.
      if (!spectator && next.eventView && next.me != null) {
        const current = next.eventView,
          old = room?.eventView
        if (next.phase === 'finished' && room?.phase === 'playing' && current.ranks[next.me] === 1)
          sound('win')
        else if (next.phase === 'playing' && current.turn === next.me && old?.turn !== next.me) {
          if (next.config.clock.mode === 'correspondence' ? $prefs.async : $prefs.turn) {
            sound('turn')
            desktopTurn()
          }
        } else if (old && old.revision < current.revision) sound('card')
      }
      if (room && room.phase !== next.phase) window.scrollTo(0, 0)
      const returning = !synchronized && !document.hidden
      room = next
      synchronized = true
      if (
        returning &&
        next.paused &&
        next.me != null &&
        next.eventView?.players[next.me]?.active &&
        !busy
      )
        void send('resume')
    } catch (e) {
      if (queue.active && $online && request === generation) {
        synchronized = false
        failure = (e as Error).message
      }
    }
  }
  async function send(op: string, data: object = {}) {
    if (busy || !$online || !synchronized || !queue.active) return false
    busy = true
    try {
      const setupRevision = [
        'ready',
        'seat',
        'bot',
        'remove',
        'start',
        'applyTemplate',
        'chat',
      ].includes(op)
        ? room?.setupRevision
        : undefined
      await call('play.' + op, { id, key: secret, setupRevision, ...data })
      if (!queue.active) return true
      if (op === 'leave' && room?.phase === 'waiting') go('/play')
      else await load()
      return true
    } catch (e) {
      if (!queue.active) return false
      sound('error')
      toast((e as Error).message, true)
      if ($online) await load()
      return false
    } finally {
      busy = false
    }
  }
  // The result and review pages need the score sheet of a finished table.
  $: active = room?.phase === 'finished' && room.view && !overlay ? (room as Active) : null
</script>

<svelte:window on:pageshow={(event) => event.persisted && refreshOnReturn()} />
<svelte:document on:visibilitychange={refreshOnReturn} />

{#if room?.phase === 'playing'}<ClockWarning {room} {syncing} {overlay} {clockOffset} />{/if}
{#if failure}
  <div class="stack">
    <p class="error">{failure}</p>
    <div class="row">
      <button on:click={() => load()}>再読み込み</button><a href="#/play"> ロビーに戻る </a>
    </div>
  </div>
{:else if !room}
  <p class="empty" role="status">{$online ? '部屋を確認しています。' : '再接続を待っています。'}</p>
{:else if room.eventView && !active}
  <EventRoom {room} {overlay} {syncing} {send} busy={locked} {spectator} {secret} {clockOffset} />
{:else if !active}
  {#if overlay}<p class="tag">開始待ち</p>{:else}
    {#if syncing}
      <p class="warning" role="status">
        {$online ? '待合室を更新しています。' : '再接続後に待合室を更新します。'}
      </p>
    {/if}
    <Waiting {room} {send} busy={locked} {spectator} {secret} reload={load} />{/if}
{:else if mode === 'replay'}
  <Review room={active} {secret} />
{:else}
  <Result room={active} {secret} busy={locked} {send} />
{/if}
