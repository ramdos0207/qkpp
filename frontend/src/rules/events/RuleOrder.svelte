<script lang="ts">
  import { ArrowDown, ArrowUp, CodeXml, GripVertical } from 'lucide-svelte'
  import { tick } from 'svelte'

  export let order: string[]
  export let rules: { id: string; rule: string }[]
  export let move: (from: number, to: number) => void
  export let edit: (id: string) => void

  let list: HTMLOListElement
  let handles: HTMLButtonElement[] = []
  let from = -1
  let target = -1
  let message = ''
  let touch: number | undefined

  function cancel() {
    from = target = -1
    touch = undefined
  }
  async function reorder(start: number, end: number, focus = false) {
    cancel()
    if (start < 0 || start === end || end < 0 || end >= order.length) return
    message = order[start] + '.ts を' + (end + 1) + '番目に移動しました。'
    move(start, end)
    if (focus) {
      await tick()
      handles[end]?.focus()
    }
  }
  function hit(e: PointerEvent) {
    const row = document.elementFromPoint(e.clientX, e.clientY)?.closest('li')
    return row?.parentElement === list ? Array.from(list.children).indexOf(row) : -1
  }
  function startTouch(e: PointerEvent, i: number) {
    if (e.pointerType === 'mouse' || !e.isPrimary || e.button !== 0) return
    touch = e.pointerId
    from = i
    ;(e.currentTarget as HTMLButtonElement).setPointerCapture(e.pointerId)
  }
  function keyboard(e: KeyboardEvent, i: number) {
    if (e.key === 'Escape') cancel()
    if (!['ArrowUp', 'ArrowDown'].includes(e.key)) return
    e.preventDefault()
    void reorder(i, i + (e.key === 'ArrowUp' ? -1 : 1), true)
  }
</script>

{#if order.length}
  <ol aria-label="ルールの実行順" bind:this={list}>
    {#each order as id, i}
      <li
        class="spread"
        class:dragging={from === i}
        class:before={target === i && from > i}
        class:after={target === i && from >= 0 && from < i}
        on:dragover={(e) => {
          if (from < 0) return
          e.preventDefault()
          target = i
        }}
        on:dragleave={(e) => {
          if (!e.currentTarget.contains(e.relatedTarget as Node | null)) target = -1
        }}
        on:drop={(e) => {
          if (from < 0) return
          e.preventDefault()
          void reorder(from, i)
        }}
      >
        <button
          class="bare handle"
          aria-label={id + '.ts を並べ替え'}
          title="ドラッグまたは上下キーで並べ替え"
          disabled={order.length < 2}
          draggable={order.length > 1}
          on:dragstart={(e) => {
            if (touch !== undefined) return e.preventDefault()
            from = i
            e.dataTransfer!.effectAllowed = 'move'
            e.dataTransfer!.setData('text/plain', id + '.ts')
          }}
          on:dragend={cancel}
          bind:this={handles[i]}
          on:pointerdown={(e) => startTouch(e, i)}
          on:pointermove={(e) => {
            if (touch === e.pointerId) target = hit(e)
          }}
          on:pointerup={(e) => {
            if (touch === e.pointerId) void reorder(from, hit(e))
          }}
          on:pointercancel={(e) => {
            if (touch === e.pointerId) cancel()
          }}
          on:lostpointercapture={() => {
            if (touch !== undefined) cancel()
          }}
          on:keydown={(e) => keyboard(e, i)}
        >
          <GripVertical size={20} />
          <span class="num">{i + 1}</span>
          <span class="description">
            {rules.find((r) => r.id === id)?.rule ?? id}
            <small>{id}.ts</small>
          </span>
        </button>
        <div class="row moves">
          <button
            class="icon"
            aria-label={id + 'を上へ'}
            disabled={!i}
            on:click={() => reorder(i, i - 1, true)}
          >
            <ArrowUp size={16} />
          </button>
          <button
            class="icon"
            aria-label={id + 'を下へ'}
            disabled={i === order.length - 1}
            on:click={() => reorder(i, i + 1, true)}
          >
            <ArrowDown size={16} />
          </button>
          <button on:click={() => edit(id)}><CodeXml size={16} />編集</button>
          <button on:click={() => move(i, -1)}>外す</button>
        </div>
      </li>
    {/each}
  </ol>
  <span class="sr-only" aria-live="polite">{message}</span>
{:else}
  <p>このタイミングに登録したルールはありません。</p>
{/if}

<style>
  ol {
    list-style: none;
    padding: 0;
  }
  li {
    padding: 12px 0;
    border-bottom: 2px solid var(--line);
    position: relative;
    gap: 8px;
    overflow-wrap: anywhere;
  }
  .handle {
    text-align: left;
    justify-content: start;
    min-height: 44px;
    flex: 1 1 10rem;
    font-size: var(--md);
    cursor: grab;
    touch-action: none;
    user-select: none;
  }
  .handle :global(svg) {
    flex-shrink: 0;
  }
  .handle:disabled {
    cursor: default;
    opacity: 1;
    touch-action: auto;
  }
  .handle:disabled :global(svg) {
    visibility: hidden;
  }
  small {
    display: block;
    color: var(--muted);
    font-weight: 400;
    letter-spacing: 0;
  }
  .num {
    background: var(--surface);
    padding: 4px 8px;
    border-radius: var(--radius);
  }
  .description {
    min-width: 0;
  }
  .moves {
    margin-left: auto;
  }
  .dragging {
    background: var(--subtle);
    color: var(--accent);
  }
  .before::before,
  .after::after {
    content: '';
    position: absolute;
    width: 100%;
    height: 4px;
    background: var(--accent);
    pointer-events: none;
  }
  .before::before {
    top: 0;
  }
  .after::after {
    bottom: 0;
  }
  @media (max-width: 767px) {
    .moves {
      margin-left: 0;
    }
  }
</style>
