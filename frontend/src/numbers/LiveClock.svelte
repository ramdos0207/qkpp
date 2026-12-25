<script lang="ts">
  import { untrack, type Snippet } from 'svelte'
  import { prefs } from '../app'
  import { clock, type Setup, type Frame } from './board'
  import ScreenAwake from './ScreenAwake.svelte'

  interface Props {
    setup: Setup
    frame: Frame
    places: number[]
    disabled: boolean
    initial: boolean
    reset: () => void
    configuring?: boolean
    adjust: (seat: number, ms: number) => void
    children?: Snippet
  }

  let {
    setup = $bindable(),
    frame,
    places,
    disabled,
    initial,
    reset,
    configuring = false,
    adjust,
    children,
  }: Props = $props()
  const formats = [
    { minutes: 0.5, increment: 0, title: '1手30秒' },
    { minutes: 1, increment: 0, title: '1手1分' },
    { minutes: 2, increment: 0, title: '1手2分' },
    { minutes: 3, increment: 2, title: '3分+2秒' },
    { minutes: 5, increment: 5, title: '5分+5秒' },
    { minutes: 10, increment: 10, title: '10分+10秒' },
  ]
  function apply(minutes: number, increment: number) {
    setup = { ...setup, minutes, increment, mode: increment ? 'total' : 'turn' }
    reset()
  }
  const initialSeat = untrack(() => frame.seat)
  let turn = $state(initialSeat)
  let seat = $state(initialSeat)
  $effect(() => {
    if (turn !== frame.seat || seat >= frame.values.length || places.includes(seat)) {
      turn = frame.seat
      seat = turn
    }
  })
  const remaining = $derived(frame.values[seat])
  let seconds = $derived(Math.ceil(remaining / 1000))
  const locked = $derived(disabled || frame.running)
</script>

{#if initial}
  <div class="formats" role="group" aria-label="時計のプリセット">
    {#each formats as f}
      <button disabled={locked} onclick={() => apply(f.minutes, f.increment)}>{f.title}</button>
    {/each}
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
      onchange={() => {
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
{@render children?.()}
<details data-configuring={configuring || undefined}>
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
          onclick={() => adjust(seat, Math.max(0, remaining + by * 1000))}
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
        onclick={() => adjust(seat, seconds * 1000)}
      >
        反映
      </button>
    </div>
    <div><button disabled={locked} onclick={reset}>時計をリセット</button></div>
  </div>
</details>
<ScreenAwake running={frame.running} />

<style>
  .correction {
    gap: 8px;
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
