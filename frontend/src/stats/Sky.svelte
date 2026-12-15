<script lang="ts">
  import { numberInfo, prefs } from '../app'
  import { fullSkySide, skyWindow, numeric, type Entry } from './model'
  import { Minus, Plus } from 'lucide-svelte'
  export let subject = ''
  export let entries: Entry[]
  let level = 1
  let selected = '47'
  let showing = 'all'
  const sizes = [11, 31, 51, 101, 151, 251, fullSkySide]
  let center = ''
  let canvas: HTMLCanvasElement
  let width = 0
  $: side = sizes[level]
  $: if (center && !lit.has(center) && Number(center) > fullSkySide ** 2) center = ''
  $: remote = Number(center) > fullSkySide ** 2
  $: points = skyWindow(side, center, stars)
  $: lit = new Map(entries.filter((e) => e.prime).map((e) => [e.number, e]))
  $: stars = [...lit.keys()].sort(numeric)
  $: group = points.filter(
    (p) => showing === 'all' || (showing === 'hnp' ? lit.get(p.n)?.hnp : lit.has(p.n)),
  )
  $: if (group.length && !group.some((p) => p.n === selected)) selected = group[0].n
  $: if (canvas && width) draw(canvas, width, side, group, lit, selected, $prefs.tertiary)
  function draw(
    c: HTMLCanvasElement,
    size: number,
    w: number,
    dots: typeof points,
    found: typeof lit,
    current: string,
    highlight: string,
  ) {
    const ratio = Math.min(3, window.devicePixelRatio || 1)
    const ctx = c.getContext('2d')
    if (!ctx) return
    c.width = c.height = Math.floor(size * ratio)
    ctx.scale(ratio, ratio)
    const step = size / w
    for (const { x, y, n } of dots) {
      const cx = (x + 0.5) * step,
        cy = (y + 0.5) * step
      const entry = found.get(n)
      const radius = entry
        ? Math.max(2.5, Math.min(7, step * 0.33))
        : Math.min(4, Math.max(0.65, step * 0.13))
      ctx.fillStyle = entry?.discovery
        ? highlight
        : entry?.hnp
          ? '#8cf0ae'
          : entry
            ? '#ffffff'
            : '#53665e'
      ctx.beginPath()
      ctx.arc(cx, cy, radius, 0, Math.PI * 2)
      ctx.fill()
      if (n === current) {
        ctx.beginPath()
        ctx.strokeStyle = '#ffdf7b'
        ctx.lineWidth = 2
        ctx.arc(cx, cy, Math.max(6, radius + 4), 0, Math.PI * 2)
        ctx.stroke()
      }
      if (w === 11 && step > 22 && n.length * 7 + 3 < step) {
        ctx.font = 'bold 12px "IBM Plex Sans"'
        ctx.fillStyle = '#eaf4ef'
        ctx.textAlign = 'center'
        ctx.fillText(n, cx, cy + Math.min(18, step * 0.42))
      }
    }
  }
  function point(e: MouseEvent) {
    const rect = canvas.getBoundingClientRect()
    if (!group.length) return
    const x = ((e.clientX - rect.left) / rect.width) * side - 0.5
    const y = ((e.clientY - rect.top) / rect.height) * side - 0.5
    let closest = Infinity
    for (const p of group) {
      const d = (p.x - x) ** 2 + (p.y - y) ** 2
      if (d < closest) {
        closest = d
        selected = p.n
      }
    }
  }
  function step(dir: number) {
    const from = group.findIndex((p) => p.n === selected)
    const next = from < 0 ? 0 : (from + dir + group.length) % group.length
    if (group[next]) selected = group[next].n
  }
  function jump(n: string) {
    if (!n) return
    if (showing === 'hnp' && !lit.get(n)?.hnp) showing = 'met'
    if (showing === 'all' && Number(n) > fullSkySide ** 2) showing = 'met'
    selected = n
    center = Number(n) > side * side ? n : ''
  }
  function zoom() {
    if (!level) return
    level--
    if (group.length && (center || Number(selected) > sizes[level] ** 2)) center = selected
  }
</script>

<div class="sky">
  <div class="map">
    <button
      class="bare"
      aria-label="螺旋上で素数を選ぶ"
      on:click={point}
      on:keydown={(e) => {
        if (e.key === 'ArrowRight' || e.key === 'ArrowLeft') {
          e.preventDefault()
          step(e.key === 'ArrowRight' ? 1 : -1)
        } else if (group.length && (e.key === 'Enter' || e.key === ' ')) {
          e.preventDefault()
          numberInfo(selected, subject)
        }
      }}
    >
      <canvas bind:this={canvas} bind:clientWidth={width}></canvas>
    </button>
  </div>
  <div class="stack">
    <h2>ウラムの螺旋</h2>
    <p>中心の1から右へ進み、反時計回りに数を並べました。点を選ぶと、その素数を調べられます。</p>
    <div class="spread">
      <div class="row">
        <button
          class="icon"
          aria-label="縮小"
          disabled={level === sizes.length - 1}
          on:click={() => level++}
        >
          <Minus size={16} />
        </button>
        <button class="icon" aria-label="拡大" disabled={!level} on:click={zoom}>
          <Plus size={16} />
        </button>
      </div>
      {#if center}
        <button
          on:click={() => {
            center = ''
            level = 1
            showing = 'all'
          }}
        >
          中心に戻る
        </button>
      {:else}<small class="num">1 〜 {side * side}</small>{/if}
    </div>
    {#if center}
      <small>
        選んだ星の周囲 {side} × {side} マス{remote
          ? '。この範囲では出会った素数だけを表示します。'
          : ''}
      </small>
    {/if}
    <select aria-label="表示する星" bind:value={showing}>
      <option value="all" disabled={remote}>すべての素数</option>
      <option value="met">出会った素数だけ</option>
      <option value="hnp">HNPだけ</option>
    </select>
    <div class="legend">
      <span><i style:background="var(--tertiary)"></i>新種発見</span><span>
        <i style:background="#8cf0ae"></i>HNP
      </span>
      <span><i style:background="#fff"></i>その他の出会い</span><span>
        <i style:background="#53665e"></i>未発見
      </span>
    </div>
    <div class="panel stack">
      {#if group.length}
        <div class="spread">
          <button aria-label="前へ（前の素数）" on:click={() => step(-1)}>前へ</button><b
            class="num"
            aria-live="polite"
          >
            {selected}
          </b><button aria-label="次へ（次の素数）" on:click={() => step(1)}>次へ</button>
        </div>
        <button class="primary" on:click={() => numberInfo(selected, subject)}>図鑑で見る</button>
      {:else}<p>範囲内に該当する星はありません。縮小するか、表示する星を変えてください。</p>{/if}
    </div>
    {#if stars.length}
      <label class="field">
        出会った素数から探す<select
          value={stars.includes(selected) ? selected : ''}
          on:change={(e) => jump(e.currentTarget.value)}
        >
          <option value="" disabled>選択してください</option>
          {#each stars as n}<option value={n}>{n}</option>{/each}
        </select>
      </label>
    {/if}
  </div>
</div>

<style>
  .sky {
    display: grid;
    grid-template-columns: minmax(0, 1.5fr) minmax(0, 1fr);
    gap: 32px;
    align-items: start;
  }
  .map {
    padding: 12px;
    background: #0b1815;
    border-radius: var(--large-radius);
  }
  .map button,
  canvas {
    display: block;
    width: 100%;
    aspect-ratio: 1;
    cursor: crosshair;
  }
  .legend {
    display: grid;
    grid-template-columns: repeat(2, 1fr);
    gap: 8px;
    color: white;
    background: #0b1815;
    padding: 12px;
    border-radius: var(--radius);
    font-size: var(--sm);
  }
  i {
    display: inline-block;
    width: 8px;
    height: 8px;
    margin-right: 8px;
    border-radius: 50%;
  }
  .stack,
  select,
  .field {
    min-width: 0;
    max-width: 100%;
  }
  b.num {
    min-width: 0;
    word-break: break-all;
    font-size: var(--xl);
  }
  @media (max-width: 767px) {
    .sky {
      grid-template-columns: minmax(0, 1fr);
      gap: 16px;
    }
  }
</style>
