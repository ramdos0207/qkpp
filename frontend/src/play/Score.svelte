<script lang="ts">
  import { cardsOnly } from './mode'
  import { onMount, tick } from 'svelte'
  import Card from '../Card.svelte'
  import Played from './Played.svelte'
  import { changesOrder, eventLabel } from './draft'
  import type { MoveRecord } from '../rules/types'
  import type { Annotation } from './scan'
  import type { Active } from './api'
  interface Props {
    labelFor?: (m: MoveRecord, players: Active['players']) => string
    title?: string
    room: Active
    seek?: (index: number) => void
    index?: number
    flagged?: Set<number>
    notes?: Map<number, Annotation>
    visibleRows?: number[]
  }

  let {
    labelFor = eventLabel,
    title = '数譜',
    room,
    seek,
    index = -1,
    flagged = new Set(),
    notes,
    visibleRows = $bindable([]),
  }: Props = $props()
  let scroll = $state<HTMLDivElement>()!
  // Only a finished, immutable score has review notes. Observe the rows
  // intersecting both the page and the scrollable log.
  onMount(() => {
    if (!notes) return
    const visible = new Set<number>()
    const observer = new IntersectionObserver((entries) => {
      for (const entry of entries) {
        const i = Number((entry.target as HTMLElement).dataset.index)
        if (entry.isIntersecting) visible.add(i)
        else visible.delete(i)
      }
      visibleRows = [...visible].sort((a, b) => a - b)
    })
    for (const row of scroll.querySelectorAll('[data-index]')) observer.observe(row)
    return () => observer.disconnect()
  })
  let count = $state(-1)
  let focused = $state(-1)
  let expanded = $state(-1)
  let unread = $state(0)
  let above = $state(false)
  function atEnd() {
    return scroll.scrollTop + scroll.clientHeight >= scroll.scrollHeight - 12
  }
  function scrolled() {
    if (seek || !scroll) return
    above = !atEnd()
    if (!above) unread = 0
  }
  function latest() {
    if (!scroll) return
    scroll.scrollTo({ top: scroll.scrollHeight })
    unread = 0
    above = false
  }
  async function follow(n: number) {
    const reset = count < 0 || n < count
    const near = reset || atEnd()
    if (reset) expanded = -1
    else if (!near) unread += n - count
    count = n
    await tick()
    if (count !== n || !scroll) return
    if (near) latest()
    else scrolled()
  }
  async function focus(i: number) {
    focused = i
    await tick()
    if (i === index) show(Math.max(0, i - 1))
  }
  async function expand(i: number) {
    expanded = expanded === i ? -1 : i
    await tick()
    show(i)
    scrolled()
  }
  function show(i: number) {
    // Mutating the bound element directly would schedule this reactive block
    // again. At the end, rounded offsets can exceed scrollHeight by one pixel.
    const log = scroll
    const current = log?.children[i] as HTMLElement
    if (!current) return
    const top = current.offsetTop
    if (top < log.scrollTop || top + current.offsetHeight > log.scrollTop + log.clientHeight)
      log.scrollTop = Math.max(0, top - Math.max(0, (log.clientHeight - current.offsetHeight) / 2))
  }
  const rows = $derived(room.view.log)
  $effect(() => {
    if (scroll && count !== rows.length && !seek) void follow(rows.length)
  })
  $effect(() => {
    if (scroll && seek && index >= 0 && index !== focused) void focus(index)
  })
</script>

<section class="stack">
  <div class="spread">
    <h2>{title}</h2>
    {#if !seek && above}
      <button class="link" onclick={latest}>{unread ? '新着' + unread + '手' : '最新へ'}</button>
    {/if}
    <small class="muted num">{rows.length}手</small>
  </div>
  <div
    class="log"
    class:review={!!notes}
    bind:this={scroll}
    onscroll={scrolled}
    role="log"
    aria-label={title === '数譜' ? (seek ? '局後検討の数譜' : '対局中の数譜') : title}
  >
    {#each rows as m, i}
      {@const label = labelFor(m, room.players)}
      {@const knownDraw = m.drawn.length > 0 && m.drawn.every((c) => c !== '?')}
      {@const comment = notes?.get(i)?.comment}
      <div class="entry" class:selected={i + 1 === index} data-index={notes ? i : undefined}>
        {#if room.practiceFrom && room.practiceFrom === i}
          <small class="accent"><b>ここから指し直し</b></small>
        {/if}
        <div class="row">
          <span class="muted num">{i + 1}</span>
          <b>{room.players[m.seat].name}</b>
          {#if label}<small
              class:error={m.penalty || m.disqualified}
              class:muted={!m.penalty && !m.disqualified}
            >
              {label}
            </small>{/if}
          {#if changesOrder(rows, i, room.practice)}<small class="accent">
              {m.revolution ? '革命' : '革命返し'}
            </small>{/if}
          {#if m.clear && m.action.type !== 'play'}<small class="muted">場流し</small>{/if}
          {#if m.action.cards?.length || knownDraw}
            <button
              class="link detail"
              aria-expanded={expanded === i}
              aria-label={i + 1 + '手目の札を' + (expanded === i ? '閉じる' : '見る')}
              onclick={() => expand(i)}
            >
              {expanded === i ? '閉じる' : '札を見る'}
            </button>
          {/if}
        </div>
        {#if seek}
          <button
            class="link num scroll"
            aria-current={index === i + 1 ? 'step' : undefined}
            onclick={() => seek?.(i + 1)}
          >
            {m.text}
          </button>
          {#if comment}<p class="comment">{comment}</p>{/if}
          {#if flagged.has(i)}
            <button class="link correction" onclick={() => seek?.(i)}>この手を見直す</button>
          {/if}
        {:else}
          <p class="num scroll">{m.text}</p>
        {/if}
        {#if expanded === i}
          {#if m.action.type === 'play'}
            <Played
              action={m.action}
              classic={cardsOnly(room.config.settings)}
              base={room.config.settings.base}
              size={32}
            />
          {:else if m.action.cards?.length}
            <div class="cards scroll">
              {#each m.action.cards as card}<Card {card} size={32} />{/each}
            </div>
          {/if}
          {#if knownDraw}
            <small class="muted">引いた札</small>
            <div class="cards scroll">
              {#each m.drawn as card}<Card {card} size={32} />{/each}
            </div>
          {/if}
        {/if}
      </div>
    {:else}
      <p class="muted">最初の手を待っています。</p>
    {/each}
  </div>
</section>

<style>
  .stack {
    gap: 8px;
  }
  h2 {
    font-size: var(--md);
  }
  .log {
    display: grid;
    position: relative;
    grid-template-columns: minmax(0, 1fr);
    align-content: start;
    min-height: 112px;
    max-height: 280px;
    overflow-y: auto;
    font-size: var(--sm);
    overscroll-behavior: contain;
  }
  .log.review {
    max-height: 380px;
  }
  .comment {
    overflow-wrap: anywhere;
    line-height: 1.7;
  }
  .entry {
    padding: 8px 4px;
    border-bottom: 2px solid var(--line);
  }
  .entry:first-child {
    padding-top: 0;
  }
  .entry button.correction {
    color: var(--error);
    justify-content: flex-start;
  }
  .selected {
    background: var(--subtle);
  }
  .entry small,
  .entry .row .num {
    font-size: var(--xs);
  }
  .entry .num.scroll {
    display: block;
    text-align: left;
  }
  .entry button:not(.detail) {
    width: 100%;
    padding: 4px 0;
    line-height: 1.7;
  }
  .entry .detail {
    margin-left: auto;
    min-height: 28px;
    font-size: var(--xs);
  }
  .cards {
    display: flex;
    gap: 4px;
    padding-block: 4px;
  }
</style>
