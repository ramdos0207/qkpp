<script lang="ts">
  import { prefs } from '../app'
  import { clock, type Setup, type Frame } from './board'
  import ScreenAwake from './ScreenAwake.svelte'

  export let setup: Setup
  export let frame: Frame
  export let places: number[]
  export let disabled: boolean
  export let initial: boolean
  export let reset: () => void
  export let configuring: boolean
  export let adjust: (seat: number, ms: number) => void
  const formats = [
    { minutes: 0.5, increment: 0, title: '1手30秒' },
    { minutes: 1, increment: 0, title: '1手1分' },
    { minutes: 2, increment: 0, title: '1手2分' },
    { minutes: 3, increment: 2, title: '3分＋2秒' },
    { minutes: 5, increment: 5, title: '5分＋5秒' },
    { minutes: 10, increment: 10, title: '10分＋10秒' },
  ]
  function apply(minutes: number, increment: number) {
    setup = { ...setup, minutes, increment, mode: increment ? 'total' : 'turn' }
    reset()
  }
  let turn = frame.seat
  let seat = turn
  let seconds = 0
  $: if (turn !== frame.seat || seat >= frame.values.length || places.includes(seat)) {
    turn = frame.seat
    seat = turn
  }
  $: remaining = frame.values[seat]
  $: seconds = Math.ceil(remaining / 1000)
  $: locked = disabled || frame.running
</script>

{#if initial}
  <div class="stack presets">
    <strong>時計を選ぶ</strong>
    <div class="formats">
      {#each formats as f}
        <button disabled={locked} on:click={() => apply(f.minutes, f.increment)}>{f.title}</button>
      {/each}
    </div>
  </div>
{/if}
<div class="row time-settings">
  <label class="field">
    方式<select disabled={locked} bind:value={setup.mode}>
      <option value="turn">手番ごと</option>
      <option value="total">フィッシャー</option>
    </select>
  </label>
  <label class="field">
    持ち時間（分）<input
      type="number"
      disabled={locked}
      min="0.1"
      step="0.1"
      bind:value={setup.minutes}
      on:change={() => {
        if (initial) reset()
      }}
    />
  </label>
  {#if setup.mode === 'total'}
    <label class="field">
      1手の加算（秒）<input type="number" min="0" disabled={locked} bind:value={setup.increment} />
    </label>
  {/if}
  <label class="field signal">
    残り時間の合図<select bind:value={setup.signal} disabled={locked}>
      <option value={undefined}>
        個人設定（{$prefs.countdown ? $prefs.countdown + '秒前' : 'なし'}）
      </option>
      <option value={0}>なし</option>
      {#each [5, 10, 15, 30, 60] as t}<option value={t}>{t}秒前</option>{/each}
    </select>
  </label>
</div>
<slot />
<details open={!configuring}>
  <summary>残り時間の修正・リセット</summary>
  <div class="stack correction">
    {#if frame.running}<small>時計を止めてから修正してください。</small>{/if}
    <label class="field">
      修正する席
      <select bind:value={seat} disabled={locked}>
        {#each setup.players as player, i}
          <option value={i} disabled={places.includes(i)}>
            {player.name}　{clock(frame.values[i])}
          </option>
        {/each}
      </select>
    </label>
    <div class="row">
      {#each [-30, -5, 5, 30] as by}
        <button
          disabled={locked || (!remaining && by < 0)}
          on:click={() => adjust(seat, Math.max(0, remaining + by * 1000))}
        >
          {by > 0 ? '+' : ''}{by}秒
        </button>
      {/each}
    </div>
    <div class="row apply">
      <label class="field">
        残り時間（秒）
        <input type="number" disabled={locked} bind:value={seconds} min="0" step="1" />
      </label>
      <button
        disabled={locked || !Number.isSafeInteger(seconds * 1000) || seconds < 0}
        on:click={() => adjust(seat, seconds * 1000)}
      >
        反映
      </button>
    </div>
    <div><button disabled={locked} on:click={reset}>時計をリセット</button></div>
  </div>
</details>
<ScreenAwake running={frame.running} />

<style>
  .presets,
  .correction {
    gap: 8px;
  }
  .correction {
    margin-top: 8px;
  }
  .time-settings {
    align-items: end;
    gap: 16px;
  }
  .time-settings label {
    flex: 1 1 8rem;
  }
  .time-settings .signal {
    flex-basis: 14rem;
  }
  .formats {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(max(6.25rem, 30%), 1fr));
    gap: 8px;
  }
  .formats button {
    padding: 8px;
  }
  .apply {
    align-items: end;
  }
  .apply label {
    flex: 1;
  }
  input,
  select {
    width: 100%;
    min-width: 0;
  }
</style>
