<script lang="ts">
  import { LocateFixed, Minus, Plus } from 'lucide-svelte'
  import { prefs } from '../app'
  import { numeric, type Book } from './model'
  import {
    drawSky,
    fullSkySide,
    initialView,
    knownStars,
    maxScale,
    nearest,
    skyField,
    transform,
    visibleStars,
    type Point,
  } from './sky'
  import SkyDetail from './SkyDetail.svelte'

  export let book: Book | undefined
  export let error: string | undefined
  export let individual: string
  export let scope: string
  export let subject: string

  let canvas: HTMLCanvasElement
  let map: HTMLButtonElement
  let width = 0
  let height = 0
  let controlsHeight = 0
  let showing = 'all'
  let selected = ''
  let origin = '1'
  let view = initialView
  let hover = ''
  let dragged = false
  const pointers = new Map<number, Point>()

  $: known = knownStars(book?.entries ?? [])
  $: numbers = [...known.keys()].sort(numeric)
  $: field = skyField(known, showing, origin)
  $: stars = visibleStars(field, view, width, height)
  $: active = book && selected ? stars.find((s) => s.n === selected) : undefined
  $: hovered = hover ? stars.find((s) => s.n === hover) : undefined
  $: minScale = Math.min(width, height) / fullSkySide
  $: if (canvas && width && height && $prefs) drawSky(canvas, stars, view.scale)

  function reset() {
    pointers.clear()
    selected = hover = ''
    origin = '1'
    view = initialView
  }
  function close() {
    selected = ''
    map.focus({ preventScroll: true })
  }
  function jump(n: string) {
    if (!n) return
    if (!field.some((s) => s.n === n)) showing = 'met'
    origin = selected = n
    view = initialView
    map.focus({ preventScroll: true })
  }
  function step(direction: number) {
    const index = stars.findIndex((s) => s.n === selected)
    const next = index < 0 ? 0 : (index + direction + stars.length) % stars.length
    selected = stars[next]?.n ?? ''
    map.focus({ preventScroll: true })
  }
  function keydown(e: KeyboardEvent) {
    if (e.ctrlKey || e.metaKey || e.altKey) return
    if (e.shiftKey && e.key.startsWith('Arrow')) {
      const x = e.key === 'ArrowLeft' ? width / 4 : e.key === 'ArrowRight' ? -width / 4 : 0
      const y = e.key === 'ArrowUp' ? height / 4 : e.key === 'ArrowDown' ? -height / 4 : 0
      selected = ''
      move({ x: 0, y: 0 }, { x, y }, 1)
    } else if (e.key === 'ArrowRight' || e.key === 'ArrowLeft')
      step(e.key === 'ArrowRight' ? 1 : -1)
    else if (e.key === '+' || e.key === '=') zoom(1.5)
    else if (e.key === '-') zoom(1 / 1.5)
    else if (e.key === 'Home') reset()
    else return
    e.preventDefault()
  }
  function local(e: MouseEvent) {
    const rect = map.getBoundingClientRect()
    return { x: e.clientX - rect.left, y: e.clientY - rect.top }
  }
  function select(e: MouseEvent) {
    if (!e.detail) {
      if (active) close()
      else selected = nearest(stars, { x: width / 2, y: height / 2 }, Infinity)?.n ?? ''
    } else if (!dragged) {
      const hit = nearest(
        stars,
        local(e),
        e instanceof PointerEvent && e.pointerType === 'touch' ? 20 : 12,
      )
      selected = hit?.n ?? ''
    }
  }
  function move(from: Point, to: Point, factor: number) {
    const offset = (p: Point) => ({ x: p.x - width / 2, y: p.y - height / 2 })
    const scale = Math.min(maxScale, Math.max(minScale, view.scale * factor))
    view = transform(view, offset(from), offset(to), scale)
    hover = ''
  }
  function zoom(factor: number, at: Point = active ?? { x: width / 2, y: height / 2 }) {
    move(at, at, factor)
  }
  function wheel(e: WheelEvent) {
    e.preventDefault()
    const unit = e.deltaMode === 1 ? 16 : e.deltaMode === 2 ? height : 1
    zoom(Math.exp(-e.deltaY * unit * 0.002), local(e))
  }
  function down(e: PointerEvent) {
    if (e.button !== 0 || pointers.size >= 2) return
    map.setPointerCapture(e.pointerId)
    dragged = pointers.size > 0
    pointers.set(e.pointerId, local(e))
  }
  function drag(e: PointerEvent) {
    const from = pointers.get(e.pointerId)
    const to = local(e)
    if (!from) {
      if (!pointers.size && e.pointerType === 'mouse') hover = nearest(stars, to, 12)?.n ?? ''
      return
    }
    const distance = (a: Point, b: Point) => Math.hypot(a.x - b.x, a.y - b.y)
    if (!dragged && distance(from, to) < 5) return
    dragged = true
    selected = ''
    pointers.set(e.pointerId, to)
    const other = [...pointers].find(([id]) => id !== e.pointerId)?.[1]
    if (other) {
      const midpoint = (p: Point) => ({ x: (p.x + other.x) / 2, y: (p.y + other.y) / 2 })
      move(midpoint(from), midpoint(to), distance(to, other) / Math.max(1, distance(from, other)))
    } else move(from, to, 1)
  }
</script>

<svelte:window
  on:keydown={(e) => {
    if (e.key === 'Escape' && active && !document.querySelector('dialog[open]')) close()
  }}
/>

<div class="sky">
  <div class="tools row">
    <div class="scope" role="group" aria-label="夜空の範囲">
      {#each [['me', individual], ['all', 'サイト全体']] as [key, label]}
        <button
          class:primary={scope === key}
          aria-pressed={scope === key}
          on:click={() => {
            if (scope !== key) {
              scope = key
              reset()
            }
          }}
        >
          <span>{label}</span>
        </button>
      {/each}
    </div>
    <select aria-label="表示する星" bind:value={showing} on:change={() => (selected = '')}>
      <option value="all">すべての星</option>
      <option value="met">出会った数</option>
      <option value="primes">素数だけ</option>
      <option value="composites">合成数だけ</option>
      <option value="hnp">HNPだけ</option>
    </select>
    <div class="legend">
      <span><i class="discovery"></i>新種発見</span>
      <span><i class="hnp"></i>HNP</span>
      <span><i></i>出会った素数</span>
      <span><i class="composite"></i>合成数</span>
      <span><i class="unlit"></i>未発見</span>
    </div>
  </div>
  {#if error}
    <p class="error">{error}</p>
  {:else if !book}
    <p class="empty" role="status">読み込み中…</p>
  {:else}
    <div class="map" bind:clientWidth={width} bind:clientHeight={height}>
      <button
        bind:this={map}
        class="bare surface"
        class:target={hovered}
        aria-label="ウラムの螺旋で数を選ぶ"
        aria-describedby="sky-help"
        aria-expanded={!!active}
        on:pointerdown={down}
        on:pointermove={drag}
        on:lostpointercapture={(e) => pointers.delete(e.pointerId)}
        on:pointerleave={() => (hover = '')}
        on:wheel|nonpassive={wheel}
        on:click={select}
        on:keydown={keydown}
      >
        <canvas bind:this={canvas}></canvas>
      </button>
      <span class="sr-only" id="sky-help">
        ドラッグで移動、スクロールで拡大縮小します。左右キーで星を選び、Shiftと矢印キーで移動、+と-で拡大縮小、Homeで中心に戻ります。
      </span>
      <span class="sr-only" aria-live="polite">{active?.n ?? ''}</span>
      {#if !stars.length}
        <p class="empty" role="status">
          この範囲に星はありません。表示する星や範囲を変えてください。
        </p>
      {/if}
      {#each [active, hovered] as marker, i}
        {#if marker && (!i || marker !== active)}
          <span
            class="marker"
            class:preview={i}
            style:left={marker.x + 'px'}
            style:top={marker.y + 'px'}
          ></span>
        {/if}
      {/each}
      {#if active}
        {#key active.n}
          <SkyDetail
            star={active}
            {subject}
            {width}
            height={height - controlsHeight}
            {close}
            {step}
            single={stars.length === 1}
          />
        {/key}
      {/if}
      <div class="controls row" bind:offsetHeight={controlsHeight}>
        {#if numbers.length}
          <select
            aria-label="出会った数から探す"
            on:change={(e) => {
              jump(e.currentTarget.value)
              e.currentTarget.value = ''
            }}
          >
            <option value="" disabled selected>数を探す</option>
            {#each numbers as n}<option value={n}>{n}</option>{/each}
          </select>
        {/if}
        <button class="icon home" title="中心に戻る" aria-label="中心に戻る" on:click={reset}>
          <LocateFixed size={20} />
        </button>
        <button
          class="icon"
          title="縮小"
          aria-label="縮小"
          disabled={view.scale <= minScale}
          on:click={() => zoom(1 / 1.5)}
        >
          <Minus size={20} />
        </button>
        <button
          class="icon"
          title="拡大"
          aria-label="拡大"
          disabled={view.scale >= maxScale}
          on:click={() => zoom(1.5)}
        >
          <Plus size={20} />
        </button>
      </div>
    </div>
  {/if}
</div>

<style>
  .sky {
    --sky-bg: #0b1815;
    --sky-met: #fff;
    --sky-unlit: #657e76;
    --sky-composite: #ddd;
    --sky-hnp: color-mix(in srgb, var(--accent-fill) 52%, white);
    --sky-discovery: color-mix(in srgb, var(--tertiary) 60%, white);
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 12px;
  }
  :global([data-contrast='high']) .sky {
    --sky-unlit: #96aca5;
  }
  .scope {
    display: flex;
    max-width: 100%;
  }
  .scope button {
    padding-inline: 12px;
  }
  .scope button:first-child {
    border-radius: var(--radius) 0 0 var(--radius);
  }
  .scope button:last-child {
    flex: none;
    border-radius: 0 var(--radius) var(--radius) 0;
  }
  .scope span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  select {
    width: auto;
    font-size: var(--sm);
    padding-inline: 8px;
  }
  .legend {
    display: flex;
    align-items: center;
    justify-content: center;
    flex-wrap: wrap;
    gap: 4px 12px;
    margin-left: auto;
    background: var(--sky-bg);
    color: var(--sky-met);
    font-size: var(--sm);
    border-radius: var(--radius);
    padding: 8px 12px;
    min-height: 44px;
  }
  .legend span {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  i {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--sky-met);
  }
  .discovery {
    background: var(--sky-discovery);
  }
  .hnp {
    background: var(--sky-hnp);
  }
  .unlit {
    background: var(--sky-unlit);
  }
  .composite {
    background: none;
    border: 2px solid var(--sky-composite);
    border-radius: 0;
  }
  .map {
    flex: 1;
    min-height: 288px;
    position: relative;
    align-self: center;
    width: 100cqw;
    background: var(--sky-bg);
    overflow: hidden;
  }
  .surface.bare,
  canvas {
    position: absolute;
    inset: 0;
    display: block;
    width: 100%;
    height: 100%;
    border-radius: 0;
    user-select: none;
    touch-action: none;
    cursor: grab;
    outline-offset: -4px;
  }
  .target.bare {
    cursor: pointer;
  }
  .surface:active {
    cursor: grabbing;
  }
  canvas {
    cursor: inherit;
    font-size: var(--xs);
  }
  .map .empty {
    position: absolute;
    top: 50%;
    width: 100%;
    transform: translateY(-50%);
    pointer-events: none;
    color: var(--sky-met);
  }
  .marker {
    position: absolute;
    transform: translate(-50%, -50%);
    width: 28px;
    height: 28px;
    border: 2px solid var(--sky-met);
    border-radius: 50%;
    pointer-events: none;
  }
  .preview {
    opacity: 0.5;
  }
  .controls {
    position: absolute;
    inset: auto 16px 0;
    padding-bottom: max(16px, env(safe-area-inset-bottom));
    flex-wrap: nowrap;
    pointer-events: none;
  }
  .controls > * {
    pointer-events: auto;
  }
  .home {
    margin-left: auto;
  }
  .controls select {
    width: 10em;
  }
  @media (max-width: 767px) {
    .tools {
      justify-content: space-between;
    }
    .scope button {
      padding-inline: 8px;
    }
    .legend {
      width: 100%;
      gap: 4px 8px;
      padding: 8px;
      letter-spacing: 0;
      font-size: var(--xs);
      min-height: 0;
    }
    .tools select {
      padding-inline: 4px;
    }
  }
</style>
