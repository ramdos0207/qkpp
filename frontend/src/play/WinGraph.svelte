<script lang="ts">
  import type { MoveRecord } from '../rules/types'
  import { swing } from './replay'

  export let players: { name: string }[]
  export let followed: number
  export let history: number[][]
  export let estimate: string | undefined
  export let index: number
  export let seek: (index: number) => void
  export let log: MoveRecord[] | undefined = undefined
  export let from = 0
  export let disabled = false

  $: offset = index - from
  $: points = history.map((rates, i) => x(i) + ',' + y(rates[followed])).join(' ')
  $: change = log && swing(log, history, followed)

  function x(i: number) {
    return 52 + (340 * i) / Math.max(1, history.length - 1)
  }
  function y(percent: number) {
    return 108 - percent
  }
</script>

<section class="graph">
  <div class="spread">
    <h2>推定勝率</h2>
    <strong class="accent num">{history[offset][followed].toFixed(1)}%</strong>
  </div>
  <select bind:value={followed} aria-label="勝率を表示する人">
    {#each players as p, i}<option value={i}>{p.name}</option>{/each}
  </select>
  <div class="plot">
    <svg viewBox="0 0 400 116" role="img" aria-label={players[followed].name + 'の推定勝率の推移'}>
      {#each [0, 50, 100] as line}
        <text
          x="44"
          y={y(line) + 4}
          text-anchor="end"
          stroke="none"
          fill="var(--muted)"
          font-size="14"
        >
          {line}%
        </text>
        <line x1="52" x2="392" y1={y(line)} y2={y(line)} stroke="var(--line)" />{/each}
      <polyline {points} fill="none" stroke="var(--accent)" stroke-linejoin="round" />
      <line
        x1={x(offset)}
        x2={x(offset)}
        y1="8"
        y2="108"
        stroke="var(--muted)"
        stroke-dasharray="4 4"
      />
      <circle cx={x(offset)} cy={y(history[offset][followed])} r="6" fill="var(--accent)" />
    </svg>
    <input
      type="range"
      min={from}
      max={from + history.length - 1}
      {disabled}
      value={index}
      aria-label="勝率グラフで局面を選択"
      aria-valuetext={index + '手後、推定勝率' + history[offset][followed].toFixed(1) + '%'}
      on:input={(e) => {
        if (!disabled) seek(+e.currentTarget.value)
      }}
    />
  </div>
  {#if change}
    <small>
      上がりを除く出し手で最大の変化
      <button class="link" on:click={() => change && seek(change.index)}>
        {change.index + 1}手目（{change.delta > 0 ? '+' : ''}{change.delta.toFixed(1)}ポイント）
      </button>
    </small>
  {/if}
  <small class="muted">
    {estimate || '残り枚数と手番から算出した目安です。'}
  </small>
</section>

<style>
  .graph {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 8px;
  }
  svg {
    display: block;
    width: 100%;
    stroke-width: 2;
  }
  .plot {
    position: relative;
  }
  .plot input {
    position: absolute;
    left: 13%;
    width: 85%;
    top: 0;
    height: 100%;
    margin: 0;
    padding: 0;
    opacity: 0;
    cursor: crosshair;
  }
  .plot:focus-within {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
</style>
