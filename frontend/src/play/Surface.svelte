<script lang="ts">
  import type { Active, Send } from './api'
  import { hasRule, type View } from '../rules/types'
  import Stage from './Stage.svelte'

  export let room: Active
  export let busy: boolean
  export let send: Send
  export let syncing = false
  export let now = 0
  export let showNames = false
  export let spectator: View | null | undefined = undefined
  export let inspect: ((value: string) => void) | undefined = undefined
  export let quiz: { text: string; cards: string[]; title: string } | undefined = undefined
  export let stopwatch = ''
  export let subtitle = ''
  export let hideDeck = false
  export let singlePlayer = false
  export let label = ''
  export let hint = ''
  export let wide = false

  $: view = spectator ?? room.view
  $: me = spectator ? null : room.me
  $: canDraw =
    !hideDeck &&
    !busy &&
    !syncing &&
    !view.finished &&
    !room.paused &&
    me === view.turn &&
    !view.drew &&
    view.remaining > 0 &&
    !view.noDraw &&
    hasRule(room.config.settings, 'draw')
  function draw() {
    if (canDraw) void send('action', { index: view.log.length, action: { type: 'draw' } })
  }
</script>

<div class="layout" class:wide>
  <div class="stack table">
    <Stage
      {view}
      players={room.players}
      config={room.config}
      me={showNames ? null : me}
      draw={canDraw ? draw : undefined}
      timer={room.timer}
      {now}
      {syncing}
      {inspect}
      {quiz}
      {stopwatch}
      {subtitle}
      {hideDeck}
      {singlePlayer}
      {hint}
      paused={room.paused}
    />
    <slot />
  </div>
  {#if $$slots.side}
    <aside class="stack" aria-label={label || undefined}>
      <slot name="side" />
    </aside>
  {/if}
</div>

<style>
  .layout {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(240px, 26%);
    align-items: start;
    gap: 24px;
  }
  .layout.wide {
    grid-template-columns: minmax(0, 1fr) minmax(300px, 32%);
  }
  .table {
    gap: 12px;
  }
  aside {
    gap: 24px;
    font-size: var(--sm);
  }
  @media (max-width: 767px) {
    .layout,
    .layout.wide {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
