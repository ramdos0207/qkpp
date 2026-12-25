<script lang="ts">
  import { clockLabel, duration, modeLabels, ratedBotNotice, type Clock } from './api'

  interface Props {
    clock: Clock
    guest: boolean
    friendsOnly: boolean
    ranked: boolean
    tournament?: boolean
  }

  let { clock = $bindable(), guest, friendsOnly, ranked, tournament = false }: Props = $props()

  type Mode = Clock['mode']
  const initial: Record<Mode, number> = {
    none: 60,
    perTurn: 60,
    fischer: 300,
    correspondence: 86400,
  }
  const durations = [1, 3, 6, 12, 24, 48, 72, 168, 336, 720].map((hours) => hours * 3600)
  const perTurn: Clock[] = [15, 30, 60, 120].map((seconds) => ({
    mode: 'perTurn',
    seconds,
    increment: 5,
  }))
  const fischer: Clock[] = [
    [60, 3],
    [180, 5],
    [300, 5],
    [600, 10],
  ].map(([seconds, increment]) => ({ mode: 'fischer', seconds, increment }))
  const recent: Partial<Record<Mode, Clock>> = {}
  const times = $derived(
    clock.mode === 'perTurn' ? perTurn : clock.mode === 'fischer' ? fischer : [],
  )

  // Keep edits for each mode until this draft closes. Changing a number in
  // a selected shortcut must never modify the shortcut itself.
  function switchMode(mode: Mode) {
    recent[clock.mode] = { ...clock }
    clock = recent[mode] ?? { mode, seconds: initial[mode], increment: 5 }
  }
</script>

<div class="chooser">
  <div class="form-grid">
    <label class="field">
      時計
      <select value={clock.mode} onchange={(e) => switchMode(e.currentTarget.value as Mode)}>
        {#each Object.entries(modeLabels) as [id, name]}
          <option value={id} disabled={id === 'correspondence' && guest}>{name}</option>
        {/each}
      </select>
    </label>
    {#if clock.mode === 'correspondence'}
      <label class="field">
        1手あたりの時間
        <select bind:value={clock.seconds}>
          {#if !durations.includes(clock.seconds)}
            <option value={clock.seconds}>{duration(clock.seconds)}</option>
          {/if}
          {#each durations as seconds}
            <option value={seconds}>{duration(seconds)}</option>
          {/each}
        </select>
      </label>
    {:else if clock.mode !== 'none'}
      <label class="field">
        持ち時間（秒）<input
          type="number"
          inputmode="numeric"
          min="5"
          max="86400"
          bind:value={clock.seconds}
        />
      </label>
      {#if clock.mode === 'fischer'}
        <label class="field">
          1手ごとの加算（秒）<input
            type="number"
            inputmode="numeric"
            min="1"
            max="3600"
            bind:value={clock.increment}
          />
        </label>
      {/if}
    {/if}
  </div>
  {#if times.length}
    <div
      class="shortcuts"
      class:pair={clock.mode === 'fischer'}
      role="group"
      aria-label="よく使う持ち時間"
    >
      {#each times as option}
        <button
          type="button"
          aria-pressed={option.seconds === clock.seconds &&
            (clock.mode === 'perTurn' || option.increment === clock.increment)}
          onclick={() => (clock = { ...option })}
        >
          {option.mode === 'fischer' ? clockLabel(option) : duration(option.seconds)}
        </button>
      {/each}
    </div>
  {/if}
  {#if clock.mode === 'fischer'}
    <small class="muted">1局分の持ち時間に、手番を終えるたび加算します。</small>
  {:else if clock.mode === 'none' && !tournament}
    <small class="muted">
      {ranked ? '対人戦では、' : ''}手番が15分間進まないと休止します。参加者は再開できます。
    </small>
  {:else if clock.mode === 'correspondence'}
    {#if friendsOnly}
      <small class="muted">通信対局にはフレンドだけが参加できます。手番ごとに通知します。</small>
    {:else}
      <small class="warning" role="status">
        フレンド以外の参加者がいます。時計を変えるか、参加者を確認してください。
      </small>
    {/if}
  {/if}
  {#if ranked}
    <small class="muted">相手が全員botのレート戦では、{ratedBotNotice(clock)}</small>
  {/if}
</div>

<style>
  .chooser {
    display: grid;
    gap: 8px;
  }
  .form-grid {
    grid-template-columns: repeat(auto-fit, minmax(min(8.5rem, 100%), 1fr));
    gap: 12px;
    align-items: end;
  }
  .shortcuts {
    display: grid;
    gap: 8px;
    grid-template-columns: repeat(4, minmax(0, 1fr));
  }
  .shortcuts.pair {
    grid-template-columns: repeat(auto-fit, minmax(min(8.5rem, 100%), 1fr));
  }
  .shortcuts button {
    padding: 4px;
    font-size: var(--sm);
  }
  .shortcuts button[aria-pressed='true'] {
    border-color: var(--accent);
    color: var(--accent);
    background: var(--subtle);
  }
</style>
