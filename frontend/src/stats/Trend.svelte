<script lang="ts">
  import { dateText, me } from '../app'
  import { ratingGroups, type Sheet } from './model'
  import { presets, type Preset } from '../rules/types'

  interface Props {
    history: Sheet[]
    compact?: boolean
  }

  let { history, compact = false }: Props = $props()
  const category = (g: Sheet) => g.preset + ':' + Math.min(g.players.length, 3)
  const label = (key: string) => {
    const [name, players] = key.split(':')
    return presets[name as Preset] + ' ・ ' + ratingGroups[players]
  }
  let key = $state('')
  let length = $state(30)
  let chosen = $state('')
  const ranked = $derived(history.filter((g) => g.ranked && g.rating !== null))
  const keys = $derived(Array.from(new Set(ranked.map(category))))
  $effect(() => {
    if (keys.length && !keys.includes(key)) key = keys[0]
  })
  const group = $derived(ranked.filter((g) => category(g) === key))
  const games = $derived(group.slice(0, length || group.length).reverse())
  const ratings = $derived(games.map((g) => g.rating!))
  const origin = $derived(games.length ? games[0].rating! - games[0].delta! : 1500)
  const points = $derived([origin, ...ratings])
  const min = $derived(Math.floor((Math.min(...points) - 10) / 50) * 50)
  const max = $derived(Math.ceil((Math.max(...points) + 10) / 50) * 50)
  const coords = $derived(
    points.map((rating, i) => ({
      x: (i * 1000) / games.length,
      y: ((max - rating) * 160) / (max - min),
    })),
  )
  const selected = $derived(chosen ? games.findIndex((g) => g.id === chosen) : -1)
  const index = $derived(selected >= 0 ? selected : games.length - 1)
  const game = $derived(games[index])
  const peak = $derived(group.reduce((best, g) => Math.max(best, g.rating!), -Infinity))
  function select(e: MouseEvent) {
    if (!e.detail) return
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect()
    const i = Math.round(((e.clientX - rect.left) * games.length) / rect.width)
    chosen = games[Math.min(games.length, Math.max(1, i)) - 1].id
  }
</script>

{#if game}
  <section class="stack" aria-label="レートの推移">
    <div class="spread">
      <h2>レートの推移</h2>
      <div class="row">
        <select aria-label="レート区分" bind:value={key} onchange={() => (chosen = '')}>
          {#each keys as k}<option value={k}>{label(k)}</option>{/each}
        </select>
        <select aria-label="表示する期間" bind:value={length} onchange={() => (chosen = '')}>
          <option value={10}>直近10局</option>
          <option value={30}>直近30局</option>
          <option value={100}>直近100局</option>
          <option value={0}>全期間</option>
        </select>
      </div>
    </div>
    <div class="row">
      <small>現在</small><strong class="num accent">{group[0].rating}</strong>
      <small>最高</small><strong class="num">{peak}</strong>
      <small class="muted">通算{group.length}局</small>
    </div>
    <div class="plot" class:compact>
      <div class="labels num muted">
        <small>{max}</small><small>{(min + max) / 2}</small><small>{min}</small>
      </div>
      <button
        class="bare chart"
        aria-label="グラフから対局を選ぶ"
        onclick={select}
        onkeydown={(e) => {
          if (!['ArrowLeft', 'ArrowRight'].includes(e.key)) return
          e.preventDefault()
          chosen =
            games[Math.max(0, Math.min(games.length - 1, index + (e.key === 'ArrowLeft' ? -1 : 1)))]
              .id
        }}
      >
        <svg viewBox="0 0 1000 160" preserveAspectRatio="none" aria-hidden="true">
          {#each [0, 80, 160] as y}
            <line x1="0" x2="1000" y1={y} y2={y} />
          {/each}
          <polyline points={coords.map(({ x, y }) => x + ',' + y).join(' ')} />
          <line class="marker" x1={coords[index + 1].x} x2={coords[index + 1].x} y1="0" y2="160" />
        </svg>
        <span
          style:left={coords[index + 1].x / 10 + '%'}
          style:top={coords[index + 1].y / 1.6 + '%'}
        ></span>
      </button>
      <input
        aria-label="対局を選ぶ"
        type="range"
        min="0"
        max={games.length - 1}
        value={index}
        disabled={games.length === 1}
        oninput={(e) => (chosen = games[e.currentTarget.valueAsNumber].id)}
      />
    </div>
    <div class="spread selection" aria-live="polite">
      <div>
        <small class="muted">
          {dateText(game.at)}　第{group.length - games.length + index + 1}局
        </small>
        <div class="row">
          <b class="num">{game.rating}（{game.delta! > 0 ? '+' : ''}{game.delta}）</b>
          <span>{game.won ? '勝利' : game.rank + '位'}</span>
          <small>{game.players.map((p) => p.name).join(' ・ ')}</small>
        </div>
      </div>
      {#if game.public || game.players.some((p) => p.id === $me.id)}
        <a href={'#/replay/' + game.id}>この対局を見る</a>
      {/if}
    </div>
  </section>
{/if}

<style>
  select {
    width: auto;
    max-width: 100%;
  }
  strong {
    font-size: var(--xl);
    margin-right: 12px;
  }
  .plot {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    grid-template-rows: 200px auto;
    gap: 8px 16px;
    padding-right: 8px;
  }
  .plot.compact {
    grid-template-rows: 136px auto;
  }
  .labels {
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    text-align: right;
  }
  .chart {
    display: block;
    min-width: 0;
    width: 100%;
    padding: 0;
    position: relative;
    cursor: crosshair;
    overflow: visible;
    margin-block: 12px;
  }
  svg {
    width: 100%;
    height: 100%;
    display: block;
    overflow: visible;
  }
  line,
  polyline {
    stroke: var(--line);
    stroke-width: 2;
    vector-effect: non-scaling-stroke;
    fill: none;
  }
  polyline {
    stroke: var(--accent);
    stroke-linejoin: round;
  }
  .marker {
    stroke: var(--muted);
    stroke-dasharray: 4 4;
  }
  .chart span {
    position: absolute;
    width: 12px;
    height: 12px;
    transform: translate(-50%, -50%);
    border-radius: 50%;
    background: var(--accent);
    outline: 2px solid var(--bg);
  }
  input {
    grid-column: 2;
    width: 100%;
  }
  .selection {
    background: var(--surface);
    border-radius: var(--radius);
    padding: 16px;
  }
  .selection > div {
    min-width: 0;
    flex: 1 1 240px;
  }
</style>
