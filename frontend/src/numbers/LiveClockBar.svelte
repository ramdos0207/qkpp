<script lang="ts">
  import { Maximize, Minimize } from '@lucide/svelte'
  import { clock, times, type Frame, type Setup } from './board'

  interface Props {
    setup: Setup
    frame: Frame
    elapsed: number
    places: number[]
    complete: boolean
    busy: boolean
    editing: boolean
    low: boolean
    warningMs: number
    fullscreen: boolean
    switchSeat: (i: number) => void
    toggleClock: () => void
    nextTurn: () => void
    toggleFull: () => void
  }

  let {
    setup,
    frame,
    elapsed,
    places,
    complete,
    busy,
    editing,
    low,
    warningMs,
    fullscreen,
    switchSeat,
    toggleClock,
    nextTurn,
    toggleFull,
  }: Props = $props()
</script>

<div class="clock stack">
  <div class="row">
    {#each times(frame, elapsed) as remaining, i}
      <button
        class="seat"
        class:active={!complete && i === frame.seat}
        disabled={busy || complete || editing || places.includes(i)}
        class:expired={remaining <= 0}
        onclick={() => switchSeat(i)}
      >
        <span>{setup.players[i].name}</span><strong class="num">
          {places.includes(i)
            ? places.indexOf(i) + 1 + '位'
            : complete
              ? setup.players.length + '位'
              : clock(remaining)}
        </strong>
      </button>
    {/each}
  </div>
  {#if low}
    <small role="status" class="warning">残り{warningMs / 1000}秒以内です。</small>
  {/if}
  <div class="spread">
    <div class="row">
      <!-- Undo restores a declaration for correction. Keep its seat fixed,
         but let the scorekeeper resume or pause that player's clock. -->
      <button disabled={complete || busy} onclick={toggleClock}>
        {frame.running ? '一時停止' : '時計を開始'}
      </button>
      <button disabled={complete || busy || editing} onclick={nextTurn}>次の手番</button>
    </div>
    {#if document.fullscreenEnabled}
      <button class="icon" onclick={toggleFull} aria-label={fullscreen ? '全画面を終了' : '全画面'}>
        {#if fullscreen}<Minimize size={20} />{:else}<Maximize size={20} />{/if}
      </button>
    {/if}
  </div>
</div>

<style>
  .clock {
    position: sticky;
    top: 0;
    z-index: 2;
    background: var(--bg);
    padding: 8px 0;
    gap: 8px;
  }
  .seat {
    font-size: var(--sm);
    flex: 1 1 120px;
    background: var(--surface);
    min-width: 0;
    flex-wrap: wrap;
  }
  .seat:disabled {
    opacity: 1;
    color: var(--muted);
  }
  .seat strong {
    font-size: var(--xl);
  }
  .seat.active {
    background: var(--accent-fill);
    color: var(--on-accent);
    border-color: var(--accent-fill);
  }
  .expired {
    background: var(--surface);
    color: var(--error);
    border-color: var(--error);
  }
  @media (max-width: 767px) {
    .seat {
      padding: 4px;
      gap: 4px;
    }
  }
</style>
