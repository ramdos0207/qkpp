<script lang="ts">
  import { route } from '../app'
  import type { Active } from './api'
  import { changesOrder, eventLabel } from './draft'
  import { notable } from './guide'
  import { maskNames, publicLine, streamSettings } from './broadcast'
  import Stage from './Stage.svelte'

  export let room: Active
  export let now: number
  export let syncing: boolean

  const { anonymous, hideHands, recent } = streamSettings($route.slice(2))
  $: players = anonymous ? maskNames(room.players) : room.players
  $: config = hideHands
    ? {
        ...room.config,
        settings: { ...room.config.settings, openHands: false },
      }
    : room.config
  $: first = Math.max(0, room.view.log.length - recent, room.practiceFrom || 0)
  $: rows = recent ? room.view.log.slice(first) : []
</script>

{#if !room.official}
  <div class="note">
    <b>{room.label}</b>　{anonymous ? '改変あり' : notable(config.settings).slice(0, 3).join('・')}
  </div>
{/if}
<Stage
  view={room.view}
  {players}
  {config}
  timer={room.timer}
  {now}
  {syncing}
  delayed={room.delay > 0}
  paused={room.paused}
/>
{#if rows.length}
  <div class="recent" role="log" aria-label="直近の数譜">
    {#each rows as move, i}
      <div class="line">
        <span class="muted num">{first + i + 1}</span>
        <b>{players[move.seat].name}</b>
        <div class="play">
          <strong class="num">{publicLine(move)}</strong>
          <span class:error={move.penalty}>{eventLabel(move, players)}</span>
          {#if move.clear && move.action.type !== 'play'}<span>場流し</span>{/if}
          {#if changesOrder(room.view.log, first + i, room.practice)}
            <span class="accent">{move.revolution ? '革命' : '革命返し'}</span>
          {/if}
        </div>
      </div>
    {/each}
  </div>
{/if}

<style>
  .note,
  .recent {
    background: var(--bg);
    font-size: var(--sm);
    padding: 8px 12px;
    border-radius: var(--radius);
  }
  .note,
  .line b {
    white-space: nowrap;
    text-overflow: ellipsis;
    overflow: hidden;
  }
  .note {
    margin-bottom: 8px;
  }
  .recent {
    margin-top: 8px;
  }
  .line {
    display: grid;
    grid-template-columns: 4ch minmax(0, min(25%, 192px)) minmax(0, 1fr);
    gap: 8px;
    padding-block: 4px;
  }
  .line + .line {
    border-top: 1px solid var(--line);
  }
  .play {
    overflow-wrap: anywhere;
  }
</style>
