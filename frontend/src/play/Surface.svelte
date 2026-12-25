<script lang="ts">
  import type { Snippet } from 'svelte'
  import type { Active, Send } from './api'
  import { hasRule, type View } from '../rules/types'
  import Stage from './Stage.svelte'

  interface Props {
    room: Active
    busy: boolean
    send: Send
    showNames?: boolean
    spectator?: View | null
    inspect?: (value: string) => void
    quiz?: { text: string; cards: string[]; title: string }
    stopwatch?: string
    subtitle?: string
    hideDeck?: boolean
    hidePublicHands?: boolean
    singlePlayer?: boolean
    label?: string
    wide?: boolean
    children?: Snippet
    side?: Snippet
  }

  let {
    room,
    busy,
    send,
    showNames = false,
    spectator,
    inspect,
    quiz,
    stopwatch = '',
    subtitle = '',
    hideDeck = false,
    hidePublicHands = false,
    singlePlayer = false,
    label = '',
    wide = false,
    children,
    side,
  }: Props = $props()

  const view = $derived(spectator ?? room.view)
  const me = $derived(spectator ? null : room.me)
  const canDraw = $derived(
    !hideDeck &&
      !busy &&
      !view.finished &&
      me === view.turn &&
      !view.drew &&
      view.remaining > 0 &&
      !view.noDraw &&
      hasRule(room.config.settings, 'draw'),
  )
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
      {inspect}
      {quiz}
      {stopwatch}
      {subtitle}
      {hideDeck}
      {hidePublicHands}
      {singlePlayer}
    />
    {@render children?.()}
  </div>
  {#if side}
    <aside class="stack" aria-label={label || undefined}>
      {@render side?.()}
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
