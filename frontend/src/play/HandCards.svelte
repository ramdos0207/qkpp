<script lang="ts">
  import { tick, untrack } from 'svelte'
  import { CircleHelp, Undo2 } from '@lucide/svelte'
  import Card from '../Card.svelte'
  import { prefs, type Preferences } from '../app'
  import { cardSymbol, remapOrder, sorted } from './draft'
  import { origins, type Arrivals } from './arrivals'

  interface Props {
    heading?: string
    hand: string[]
    handVersion: number
    syncing?: boolean
    indices: number[]
    reserved: Map<number, number[]>
    classic: boolean
    received: Arrivals
    select: (index: number) => void
    help: () => void
    sorting: boolean
  }

  let {
    heading = '手札',
    hand,
    handVersion,
    syncing = false,
    indices,
    reserved,
    classic,
    received,
    select,
    help,
    sorting = $bindable(),
  }: Props = $props()

  type Sort = Preferences['sort']
  type Arrangement = { sort: Sort; order: number[] }
  let order: number[] = $state([])
  let sort = $state($prefs.sort)
  let before: string[] = []
  let previousVersion = untrack(() => handVersion)
  let history: Arrangement[] = $state([])
  let buttons: HTMLButtonElement[] = $state([])
  let picked = $state<number>()
  let destination = $state<number>()
  let focused = $state(-1)
  let width = $state(640)
  let feedback = $state('')
  let gesture: { id: number; from: number; x: number; y: number; moved: boolean } | null =
    $state(null)
  let press = $state<{ version: number; index: number }>()

  function update(next: string[], version: number) {
    if (previousVersion !== version || !before.every((c, i) => next[i] === c)) {
      reset()
      history = []
      if (order.length) order = remapOrder(before, order, next)
      sorting = false
      focused = -1
    }
    previousVersion = version
    before = next
  }

  function reset() {
    picked = undefined
    destination = undefined
    gesture = null
    feedback = ''
  }
  function save() {
    history = [...history.slice(-11), { sort, order }]
  }
  function undo() {
    const last = history.at(-1)
    if (!last) return
    reset()
    history = history.slice(0, -1)
    sort = last.sort
    order = last.order
    feedback = '並びを1つ戻しました。'
  }
  function changeMode(mode: Sort) {
    save()
    reset()
    focused = -1
    if (mode === 'manual' && !order.length) order = [...sortedHand]
    sort = mode
  }
  function group() {
    const start = sortedHand.findIndex((i) => indices.includes(i))
    if (start < 0 || indices.length < 2) return
    reset()
    save()
    order = sortedHand.filter((i) => !indices.includes(i))
    order.splice(start, 0, ...indices)
    sort = 'manual'
    feedback = indices.length + '枚を選択順にまとめました。'
  }
  function collectPlans() {
    reset()
    save()
    order = [...sortedHand.filter((i) => !reserved.has(i)), ...reserved.keys()]
    sort = 'manual'
    feedback = '控えた札を控えの順に後ろへまとめました。'
  }
  function collectReceived() {
    reset()
    save()
    order = [
      ...Array.from(received.keys()).reverse(),
      ...sortedHand.filter((i) => !received.has(i)),
    ]
    sort = 'manual'
    feedback = received.size + '枚を受け取った順に前へまとめました。'
  }

  async function place(from: number, to: number | undefined, focus = false) {
    reset()
    if (to === undefined || from === to) return
    const start = sortedHand.indexOf(from)
    const end = sortedHand.indexOf(to)
    if (start < 0 || end < 0) return
    save()
    order = [...sortedHand]
    order.splice(start, 1)
    order.splice(end, 0, from)
    sort = 'manual'
    feedback = start + 1 + '枚目を' + (end + 1) + '枚目に移しました。'
    if (focus) {
      await tick()
      buttons[from]?.focus()
    }
  }
  function click(i: number, event: MouseEvent) {
    // Chrome may deliver a touch's synthetic click to the new card now
    // under the finger. Only accept the original press, or a keyboard click.
    const valid = press?.version === handVersion && press.index === i
    press = undefined
    if (event.detail && !valid) return
    if (!sorting) select(i)
    else if (picked === undefined) {
      picked = i
      feedback = ''
    } else void place(picked, i, !event.detail)
  }

  // Leave normal swipes to the browser. In arrangement mode, capture only
  // primary pen/touch pointers and keep a two-tap alternative at all times.
  function startTouch(i: number, e: PointerEvent) {
    press = { version: handVersion, index: i }
    if (!sorting || !$prefs.dragSort || !e.isPrimary || e.pointerType === 'mouse' || e.button)
      return
    gesture = { id: e.pointerId, from: i, x: e.clientX, y: e.clientY, moved: false }
    ;(e.currentTarget as HTMLButtonElement).setPointerCapture(e.pointerId)
  }
  function moveTouch(e: PointerEvent) {
    if (!gesture || e.pointerId !== gesture.id) return
    if (!gesture.moved && Math.hypot(e.clientX - gesture.x, e.clientY - gesture.y) < 8) return
    gesture.moved = true
    picked = gesture.from
    destination = sortedHand.find((i) => {
      const rect = buttons[i].getBoundingClientRect()
      return (
        e.clientX >= rect.left - 4 &&
        e.clientX <= rect.right + 4 &&
        e.clientY >= rect.top - 8 &&
        e.clientY <= rect.bottom + 8
      )
    })
  }
  function endTouch(e: PointerEvent) {
    if (!gesture || e.pointerId !== gesture.id) return
    if (gesture.moved) {
      moveTouch(e)
      press = undefined
      void place(gesture.from, destination)
    }
    gesture = null
  }
  function cancelTouch(e: PointerEvent) {
    if (gesture?.id === e.pointerId) {
      press = undefined
      reset()
    }
  }

  function vertical(i: number, direction: number) {
    const here = buttons[i].getBoundingClientRect()
    let best = i
    let bestRow = Infinity
    let bestColumn = Infinity
    for (const target of sortedHand) {
      const rect = buttons[target].getBoundingClientRect()
      const row = direction * (rect.top - here.top)
      const column = Math.abs(rect.left - here.left)
      if (row > 0 && (row < bestRow || (row === bestRow && column < bestColumn))) {
        best = target
        bestRow = row
        bestColumn = column
      }
    }
    return best
  }
  function navigate(i: number, e: KeyboardEvent) {
    if (e.metaKey || e.ctrlKey || e.shiftKey || e.isComposing) return
    if (e.altKey && !$prefs.keys) return
    const n = sortedHand.indexOf(i)
    let to: number | undefined
    switch (e.key) {
      case 'ArrowLeft':
        to = sortedHand[n - 1]
        break
      case 'ArrowRight':
        to = sortedHand[n + 1]
        break
      case 'ArrowUp':
        to = vertical(i, -1)
        break
      case 'ArrowDown':
        to = vertical(i, 1)
        break
      case 'Home':
        to = sortedHand[0]
        break
      case 'End':
        to = sortedHand.at(-1)
        break
      case 'Escape':
        if (!sorting) return
        if (picked !== undefined) reset()
        else sorting = false
        e.preventDefault()
        return
      default:
        return
    }
    e.preventDefault()
    if (to === undefined || to === i) return
    if (e.altKey) void place(i, to, true)
    else buttons[to]?.focus()
  }
  $effect.pre(() => {
    update(hand, handVersion)
  })
  // Render the new hand and its indices together, including when a play removes cards.
  const sortedHand = $derived(sorted(hand, sort, order, classic))
  export function preferredOrder() {
    if (!reserved.size) return sortedHand
    return [
      ...sortedHand.filter((i) => !reserved.has(i)),
      ...sortedHand.filter((i) => reserved.has(i)),
    ]
  }
  const entry = $derived(sortedHand.includes(focused) ? focused : sortedHand[0])
  const cardSize = $derived(
    Math.floor(
      (Math.max(44, Math.min(60, (width + 8) / Math.min(12, hand.length) - 8)) * $prefs.cardSize) /
        100,
    ),
  )
  $effect(() => {
    if (!sorting || syncing) reset()
  })
  $effect(() => {
    if (syncing) press = undefined
  })
</script>

<div class="spread handinfo">
  <h2>{heading}　<span class="num">{hand.length}枚</span></h2>
  <div class="row">
    {#if sorting}
      <button
        class="icon"
        title="並びを1つ戻す"
        aria-label="並びを1つ戻す"
        disabled={!history.length}
        onclick={undo}
      >
        <Undo2 size={16} />
      </button>
      {#if indices.length >= 2}
        <button onclick={group}>選択順にまとめる</button>
      {/if}
      {#if reserved.size}
        <button onclick={collectPlans}>控えを後ろへ</button>
      {/if}
      {#if received.size}
        <button onclick={collectReceived}>新しい札を前へ</button>
      {/if}
    {:else}
      <select
        class="sort"
        aria-label="手札の順序"
        value={sort}
        onchange={(e) => changeMode(e.currentTarget.value as Sort)}
      >
        <option value="asc">昇順</option>
        <option value="desc">降順</option>
        <option value="suit">スート順</option>
        <option value="manual">手動</option>
      </select>
    {/if}
    <button
      class:active={sorting}
      aria-pressed={sorting}
      onclick={() => {
        reset()
        sorting = !sorting
      }}
    >
      {sorting ? '完了' : '並べ替え'}
    </button>
    <button aria-label="操作の説明" title="操作の説明" class="icon" onclick={help}>
      <CircleHelp size={16} />
    </button>
  </div>
</div>
{#if sorting}
  <small class="muted" role="status">
    {#if picked !== undefined}
      {sortedHand.indexOf(picked) + 1}枚目を移す先を選んでください。
    {:else}
      {feedback || '移す札、移動先の順に選んでください。'}
    {/if}
  </small>
{/if}
<div
  class="hand"
  class:drag={sorting && $prefs.dragSort}
  role="group"
  aria-label="手札"
  bind:clientWidth={width}
>
  {#each sortedHand as i, pos (handVersion + '/' + i)}
    {@const n = indices.indexOf(i)}
    {@const plans = reserved.get(i)}
    {@const target = destination === i && picked !== undefined && i !== picked}
    <button
      class="bare card-btn"
      data-rank={cardSymbol(hand[i])}
      class:picked={picked === i}
      class:target
      class:after={target && pos > sortedHand.indexOf(picked!)}
      bind:this={buttons[i]}
      aria-pressed={sorting ? picked === i : n !== -1}
      tabindex={entry === i ? 0 : -1}
      onfocus={() => (focused = i)}
      onkeydown={(e) => navigate(i, e)}
      draggable={$prefs.dragSort}
      ondragstart={(e) => {
        if (!$prefs.dragSort || gesture) return e.preventDefault()
        press = undefined
        e.dataTransfer?.setData('text/plain', String(i))
        picked = i
      }}
      ondragover={(event) => {
        event.preventDefault()
        if (picked !== undefined) destination = i
      }}
      ondrop={(event) => {
        event.preventDefault()
        if (picked !== undefined) void place(picked, i)
      }}
      ondragend={() => {
        picked = destination = undefined
      }}
      onpointerdown={(e) => startTouch(i, e)}
      onpointermove={moveTouch}
      onpointerup={endTouch}
      onpointercancel={cancelTouch}
      onlostpointercapture={cancelTouch}
      onclick={(e) => click(i, e)}
    >
      <Card card={hand[i]} size={cardSize} selected={n !== -1} />
      {#if n !== -1}<span class="order num">{n + 1}</span>
      {:else if plans}<span class="order plan num" title={'控え' + plans.join('、')}>
          {plans.length === 1 ? '控' + plans[0] : '重複'}
        </span>
      {:else if received.has(i)}
        {@const origin = received.get(i)!}
        <span class="order" title={origins[origin]}>{origin}</span>
      {/if}
    </button>
  {/each}
</div>

<style>
  .hand {
    display: flex;
    gap: 16px 8px;
    flex-wrap: wrap;
    padding: 8px 0;
    min-width: 0;
  }
  .handinfo h2 {
    font-size: var(--md);
  }
  .handinfo button,
  .sort {
    width: auto;
    min-height: 36px;
    padding: 4px 8px;
    font-size: var(--sm);
  }
  .card-btn {
    position: relative;
    cursor: pointer;
    -webkit-user-select: none;
    user-select: none;
  }
  .drag .card-btn {
    touch-action: none;
    cursor: grab;
  }
  .order {
    position: absolute;
    top: -12px;
    right: -4px;
    background: var(--accent-fill);
    color: var(--on-accent);
    border-radius: var(--radius);
    min-width: 20px;
    line-height: 20px;
    font-size: var(--xs);
  }
  .order.plan {
    color: var(--muted);
    background: var(--surface);
    border: 2px solid var(--line);
    padding-inline: 4px;
    line-height: 16px;
  }
  .card-btn.picked,
  .active {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .card-btn.target::before {
    content: '';
    position: absolute;
    top: 0;
    bottom: 0;
    left: -6px;
    width: 4px;
    background: var(--accent);
  }
  .card-btn.target.after::before {
    left: auto;
    right: -6px;
  }
  @media (max-width: 767px) {
    .hand {
      justify-content: center;
    }
  }
</style>
