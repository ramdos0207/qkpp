<script lang="ts">
  import { onMount } from 'svelte'
  import { call, go, toast, route, me as user } from '../../app'
  import { clockLabel, ratedBotGame, ratedBotNotice, type Room, type Send } from '../../play/api'
  import { openHandsLabel } from '../types'
  import type { Form, EventView, WinEstimates } from './types'
  import WinGraph from '../../play/WinGraph.svelte'
  import { prefs } from '../../app'
  import RuleLink from '../../play/RuleLink.svelte'
  import { streamSettings } from '../../play/broadcast'
  import Share from '../../play/Share.svelte'
  import StreamLinks from '../../play/StreamLinks.svelte'
  import Chat from '../../play/Chat.svelte'
  import SaveTemplate from '../../play/SaveTemplate.svelte'
  import Board from './Board.svelte'
  const stream = streamSettings($route.slice(2))
  function broadcast(v: EventView): EventView {
    const masked = stream.anonymous || stream.hideHands
    return {
      ...v,
      names: stream.anonymous ? v.names.map((_, i) => '席' + (i + 1)) : v.names,
      hands: stream.hideHands
        ? v.hands.map((h) => h.map(() => ({ card: '?', id: null })))
        : v.hands,
      // Only the official field number and revolution flag are public even
      // when names or hands are masked. Custom displays may contain either.
      displays: masked
        ? v.displays.filter((d) => !room.custom && (d.id === 'number' || d.id === 'revolution'))
        : v.displays,
      // Custom rules may write names or cards into log text; official ones only cards.
      log:
        stream.recent && !stream.hideHands && (!stream.anonymous || !room.custom)
          ? v.log.slice(-stream.recent)
          : [],
      deck: v.deck.map(() => '?'),
      discard: masked ? v.discard.map(() => '?') : v.discard,
    }
  }
  interface Props {
    room: Room
    send: Send
    busy: boolean
    overlay: boolean
    syncing: boolean
    spectator: boolean
    secret: string
    clockOffset: number
  }

  let { room, send, busy, overlay, syncing, spectator, secret, clockOffset }: Props = $props()
  let draft = $state<EventView>()
  let replay = $state<EventView>()
  let pending = $state(false)
  let estimates = $state<WinEstimates>()
  let estimating = $state(false)
  async function estimate() {
    running = false
    estimating = true
    try {
      estimates = await call<WinEstimates>('play.estimates', { id: room.id, key: secret })
    } catch (e) {
      toast((e as Error).message, true)
    } finally {
      estimating = false
    }
  }
  let now = $state(Date.now())
  onMount(() => {
    if ($route[0] === 'replay' && room.phase === 'finished' && /^\d+$/.test($route[2]))
      void seek(+$route[2])
    const t = setInterval(() => (now = Date.now()), 500)
    return () => {
      clearInterval(t)
      clearTimeout(playTimer)
    }
  })
  let running = $state(false)
  let speed = $state(1500)
  function keys(e: KeyboardEvent) {
    if (
      room.phase !== 'finished' ||
      !view ||
      pending ||
      e.altKey ||
      e.metaKey ||
      e.ctrlKey ||
      e.defaultPrevented ||
      (e.target as Element)?.closest('input,textarea,select,[contenteditable]')
    )
      return
    const next = (
      {
        ArrowLeft: view.revision - 1,
        ArrowRight: view.revision + 1,
        Home: first,
        End: last,
      } as Record<string, number>
    )[e.key]
    if (next == null) return
    e.preventDefault()
    running = false
    void seek(Math.max(first, Math.min(last, next)))
  }
  let playTimer = 0
  function schedule(
    on: boolean,
    index: number | undefined,
    loading: boolean,
    delay: number,
    end: number,
  ) {
    clearTimeout(playTimer)
    if (on && !loading && index != null && index < end)
      playTimer = window.setTimeout(() => seek(index + 1), delay)
  }

  async function seek(replayIndex: number) {
    if (pending) return
    if (replayIndex === room.eventView?.revision) {
      running = false
      replay = undefined
      return
    }
    pending = true
    try {
      replay = (await call<Room>('play.room', { id: room.id, key: secret, spectator, replayIndex }))
        .eventView
    } catch (e) {
      running = false
      toast((e as Error).message, true)
    } finally {
      pending = false
    }
  }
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
  const settings = $derived(room.custom ? undefined : room.config.settings)
  const status = $derived(syncing ? '再接続中' : room.paused ? '休止中' : '')
  const remaining = $derived(
    !status && $prefs.liveClock && room.timer?.deadline
      ? Math.max(0, room.timer.deadline - now - clockOffset)
      : undefined,
  )
  const bank = $derived(
    remaining != null && room.config.clock.mode === 'fischer' ? room.timer?.bank : undefined,
  )
  const last = $derived(room.eventView?.revision ?? 0)
  const first = $derived(room.eventView?.replayFrom ?? last)
  const bots = $derived(room.players.map((p) => !!p.level && room.config.ranked))
  const view = $derived(
    replay ?? (draft && draft.revision === room.eventView?.revision ? draft : room.eventView),
  )
  const botsOnly = $derived(
    !!view && room.players.every((p, i) => p.level || !view.players[i]?.active),
  )
  const accessKey = $derived(room.config.access === 'private' ? room.key || secret : '')
  $effect(() => {
    schedule(running, view?.revision, pending, speed, last)
  })
</script>

<svelte:window onkeydown={keys} />
<div class="stack room">
  {#if !overlay}<div class="spread heading">
      <div class="row">
        <h1>{room.me == null ? '観戦 ・ ' : ''}{room.label}</h1>
        {#if room.me == null && room.players.some((p) => p.uid === $user.id)}
          <a href={'#/room/' + room.id}>自分の席に戻る</a>
        {/if}
        {#if room.practice}<span class="tag">
            {room.practiceFrom ? room.practiceFrom + '手後から' : ''}指し直し
          </span>{/if}
        {#if room.config.settings.openHands && !room.custom}<span class="tag">
            {openHandsLabel}
          </span>
        {:else if room.config.spectatorHands}<span class="tag">観戦者に手札を公開</span>{/if}
        <small class="muted">
          第{room.round}局{room.tournament ? ' ・ 大会' : ''}{room.config.ranked
            ? ' ・ レート戦'
            : ' ・ 非レート'}{!room.official && !room.custom ? ' ・ 改変あり' : ''} ・ {clockLabel(
            room.config.clock,
            ratedBotGame(room),
          )}
        </small>
      </div>
      <a href="#/play">ロビーへ</a>
      {#if room.eventId}<a href={'#/events/' + room.eventId}>大会に戻る</a>{/if}
    </div>
  {/if}
  {#if view}
    {#if syncing}<p class="warning" role="status">再接続中です。手番と時計を確認しています。</p>
    {:else if room.paused}
      <div class="panel stack" role="status">
        <p>
          {botsOnly
            ? '残ったbotだけで2巡進まなかったため対局を休止しました。現在の局面から再開できます。'
            : '手番が進まないか、時間切れが続いたため、対局を休止しました。参加者が再開できます。'}
        </p>
        {#if room.me != null}<button class="primary" disabled={busy} onclick={() => send('resume')}>
            対局を再開
          </button>{/if}
      </div>
    {:else if !overlay && room.phase === 'playing' && room.me != null && view.players[room.me]?.active && ratedBotGame(room)}
      <small class:warning={room.timer?.misses[room.me]}>{ratedBotNotice(room.config.clock)}</small>
    {/if}
    {#if overlay}
      <Board
        view={broadcast(view)}
        players={stream.anonymous ? [] : room.players}
        seat={-1}
        busy
        {settings}
        {remaining}
        {bank}
        {status}
        {preview}
        {act}
      >
        {#snippet side()}
          {#if room.chat && !stream.anonymous && !stream.hideHands}
            <Chat {room} {send} {busy} messages={room.chat} overlay />
          {/if}
        {/snippet}
      </Board>
    {:else}
      {#if room.phase === 'finished' && room.eventView}
        <h2>対局結果</h2>
        <div class="row">
          {#each room.eventView.names
            .map((name, i) => ({ name, rank: room.eventView!.players[i].place }))
            .sort((a, b) => a.rank - b.rank) as p}<b>{p.rank}位　{p.name}</b>{/each}
        </div>
        {#if !estimates}
          <input
            type="range"
            aria-label="再生位置"
            min={first}
            max={last}
            value={view.revision}
            disabled={pending}
            onchange={(e) => {
              running = false
              void seek(+e.currentTarget.value)
            }}
          />
        {/if}
        <div class="row">
          <button
            disabled={pending || first === last}
            onclick={() => {
              if (!running && view?.revision === last) void seek(first)
              running = !running
            }}
          >
            {running ? '一時停止' : '自動再生'}
          </button>
          <select aria-label="再生間隔" bind:value={speed}>
            {#each [500, 1500, 3000] as ms}<option value={ms}>{ms / 1000}秒</option>{/each}
          </select>
          <Share
            path={'/replay/' + room.id + '/' + view.revision + (accessKey ? '/' + accessKey : '')}
            label="この手のリンクをコピー"
          />
        </div>
        {#if first > 0}<small>再生できるのは{first}手目以降です。</small>{/if}
        <div class="row">
          <button disabled={pending || view.revision <= first} onclick={() => seek(first)}>
            最初へ
          </button>
          <button
            disabled={pending || view.revision <= first}
            onclick={() => seek(view!.revision - 1)}
          >
            1手戻す
          </button>
          <span class="num">{view.revision} / {last}手</span>
          <button
            disabled={pending || view.revision >= last}
            onclick={() => seek(view!.revision + 1)}
          >
            1手進める
          </button>
          <button disabled={pending || !replay} onclick={() => seek(last)}>終局へ</button>
          {#if !estimates}
            <button disabled={estimating || syncing} onclick={estimate}>
              {estimating ? '勝率を推定中…' : '推定勝率を表示'}
            </button>
          {/if}
        </div>
        {#if estimates}
          <div class="estimates">
            <WinGraph
              players={room.players}
              followed={room.me ?? 0}
              history={estimates.history}
              from={estimates.from}
              estimate={estimates.estimate}
              index={view.revision}
              disabled={pending}
              seek={(i) => {
                running = false
                void seek(i)
              }}
            />
          </div>
        {/if}
      {/if}
      {#key replay?.revision ?? 'live'}
        <Board
          {view}
          players={room.players}
          personal
          seat={room.me ?? -1}
          busy={busy || pending || room.paused}
          {bots}
          {settings}
          {remaining}
          {status}
          {bank}
          {preview}
          {act}
        >
          {#snippet side()}
            {#if room.phase === 'playing'}
              {#if room.chat}
                <Chat {room} {send} {busy} messages={room.chat} />
              {/if}
              <StreamLinks {room} {accessKey} />
              <div class="spread">
                {#if settings}<RuleLink {room} compact />{/if}
                {#if room.me != null && view.players[room.me].active}
                  <button
                    class="resign"
                    disabled={busy}
                    onclick={() =>
                      confirm('投了して退出しますか？') &&
                      send('leave', { expectedPhase: 'playing' })}
                  >
                    投了する
                  </button>
                {/if}
              </div>
            {/if}
          {/snippet}
        </Board>
      {/key}
      {#if room.me != null && room.phase === 'finished' && !room.eventView?.seriesFinished}
        <button disabled={busy} onclick={again}>次の局へ</button>
      {/if}
    {/if}
  {/if}
  {#if room.me != null && !overlay && room.phase !== 'playing'}
    <details>
      <summary>部屋テンプレート</summary><SaveTemplate
        {room}
        {send}
        {busy}
        fromResult={room.phase === 'finished'}
      />
    </details>
    {#if room.chat}<Chat {room} {send} {busy} messages={room.chat} />{/if}
  {/if}
</div>

<style>
  .estimates {
    width: min(100%, 480px);
  }
  .heading {
    font-size: var(--sm);
    gap: 8px;
  }
  .heading > .row {
    flex: 1;
  }
  .resign {
    padding: 4px 8px;
    min-height: 36px;
  }
  @media (max-width: 767px) {
    .room {
      gap: 8px;
    }
    h1 {
      font-size: var(--lg);
    }
    .heading small {
      font-size: var(--xs);
    }
  }
</style>
