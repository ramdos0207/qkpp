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
  export let choose: (seat: number) => void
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
  let seat = frame.seat
  let seconds = 0
  $: if (seat >= frame.values.length || places.includes(seat)) seat = frame.seat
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
<div class="form-grid">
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
  <label class="field">
    残り時間の合図<select bind:value={setup.signal} disabled={locked}>
      <option value={undefined}>
        個人設定（{$prefs.countdown ? $prefs.countdown + '秒前' : 'なし'}）
      </option>
      <option value={0}>なし</option>
      {#each [5, 10, 15, 30, 60] as t}<option value={t}>{t}秒前</option>{/each}
    </select>
  </label>
</div>
<div class="row">
  <button disabled={locked} on:click={reset}>時計をリセット</button>
  {#if initial}<button
      disabled={locked}
      on:click={() => choose(Math.floor(Math.random() * setup.players.length))}
    >
      先手を抽選
    </button>{/if}
</div>
<small>
  時計をリセットすると全員に設定した持ち時間が反映されます。停止中に席を選ぶと、加算せずに手番を変更できます。
</small>
<details
  on:toggle={(event) => {
    if (event.currentTarget.open) seat = frame.seat
  }}
>
  <summary>1人の残り時間を直す</summary>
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
  </div>
</details>
<ScreenAwake running={frame.running} />

<style>
  .presets,
  .correction {
    gap: 8px;
  }
  .formats {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(104px, 1fr));
    gap: 8px;
  }
  .formats button {
    padding: 8px;
  }
  .correction {
    padding-top: 12px;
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
