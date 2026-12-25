<script lang="ts">
  import { LocateFixed, Minus, Plus } from '@lucide/svelte'
  import { prefs } from '../app'
  import type { SkyBook } from './model'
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

  interface Props {
    book: SkyBook | undefined
    error: string | undefined
    individual: string
    playedPrimesLabel: string
    scope: string
    subject: string
  }

  let { book, error, individual, playedPrimesLabel, scope = $bindable(), subject }: Props = $props()

  let canvas = $state<HTMLCanvasElement>()!
  let map = $state<HTMLButtonElement>()!
  let width = $state(0)
  let height = $state(0)
  let controlsHeight = $state(0)
  let showing = $state('all')
  let selected = $state('')
  let view = $state(initialView)
  let hover = $state('')
  let dragged = false
  const pointers = new Map<number, Point>()

  const known = $derived(
    knownStars(
      book?.stars.map(([number, prime, first, firstKind, count, hnp, discovery]) => ({
        number,
        prime,
        first,
        firstKind,
        count,
        hnp,
        discovery,
      })) ?? [],
    ),
  )
  const field = $derived(skyField(known, showing, '1'))
  const stars = $derived(visibleStars(field, view, width, height))
  const active = $derived(book && selected ? stars.find((s) => s.n === selected) : undefined)
  const hovered = $derived(hover ? stars.find((s) => s.n === hover) : undefined)
  const minScale = $derived(Math.min(width, height) / fullSkySide)
  $effect(() => {
    if (canvas && width && height && $prefs) drawSky(canvas, stars, view.scale)
  })

  function reset() {
    pointers.clear()
    selected = hover = ''
    view = initialView
  }
  function close() {
    selected = ''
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
  onkeydown={(e) => {
    if (e.key === 'Escape' && active && !document.querySelector('dialog[open]')) close()
  }}
/>

<div class="sky">
  <div class="tools row">
    <div class="scope" role="group" aria-label="夜空の範囲">
      {#each [['me', individual], ['all', 'サイト全体']] as [key, label]}
        <button
          class:selected={scope === key}
          aria-pressed={scope === key}
          onclick={() => {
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
    <select aria-label="表示する星" bind:value={showing} onchange={() => (selected = '')}>
      <option value="all">すべての星</option>
      <option value="met">出会った数</option>
      <option value="primes">素数だけ</option>
      <option value="composites">合成数だけ</option>
      <option value="hnp">{playedPrimesLabel}だけ</option>
    </select>
    <div class="legend">
      <span><i class="discovery"></i>新種発見</span>
      <span><i class="hnp"></i>{playedPrimesLabel}</span>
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
        onpointerdown={down}
        onpointermove={drag}
        onlostpointercapture={(e) => pointers.delete(e.pointerId)}
        onpointerleave={() => (hover = '')}
        onwheel={wheel}
        onclick={select}
        onkeydown={keydown}
      >
        <canvas bind:this={canvas}></canvas>
      </button>
      <span class="sr-only" id="sky-help">
        ドラッグで移動、スクロールで拡大縮小します。左右キーで星を選び、Shiftと矢印キーで移動、+と-で拡大縮小、Homeで中心に戻ります。
      </span>
      <span class="sr-only" aria-live="polite">{active?.n ?? ''}</span>
      {#if !stars.length}
        <p class="empty" role="status">この範囲に星はありません。</p>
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
        <button class="icon" title="中心に戻る" aria-label="中心に戻る" onclick={reset}>
          <LocateFixed size={20} />
        </button>
        <button
          class="icon"
          title="縮小"
          aria-label="縮小"
          disabled={view.scale <= minScale}
          onclick={() => zoom(1 / 1.5)}
        >
          <Minus size={20} />
        </button>
        <button
          class="icon"
          title="拡大"
          aria-label="拡大"
          disabled={view.scale >= maxScale}
          onclick={() => zoom(1.5)}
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
  .scope button.selected {
    background: var(--subtle);
    border-color: var(--accent);
    color: var(--accent);
    position: relative;
    z-index: 1;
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
    inset: auto 16px 0 auto;
    padding-bottom: max(16px, env(safe-area-inset-bottom));
    flex-wrap: nowrap;
    pointer-events: none;
  }
  .controls > * {
    pointer-events: auto;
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
