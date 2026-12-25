<script lang="ts">
  import { onMount, tick, untrack } from 'svelte'
  import { cardsOnly } from './mode'
  import { hasRule } from '../rules/types'
  import { ArrowLeft, ArrowRight, Redo2, Undo2, X } from '@lucide/svelte'
  import { prefs, sound } from '../app'
  import Card from '../Card.svelte'
  import Expression from './Expression.svelte'
  import TableLine from './TableLine.svelte'
  import { draft, numeric, without, type Token } from './draft'
  import { jokerValue } from './keys'
  import {
    boundary,
    exchange,
    factorEdits,
    insertAfter,
    reverseNumber,
    setBoundary,
    type Boundary,
    type Selection,
  } from './sequence'
  import type { Active } from './api'

  interface Props {
    initial: Selection
    startOnJoker?: boolean
    room: Active
    order: number[]
    accept: (value: Selection) => void
    dismiss: () => void
  }

  let { initial, startOnJoker = false, room, order, accept, dismiss }: Props = $props()

  type Frame = Selection & { card: number }
  const symbols: Boundary[] = ['', '=', '*', '^']
  const labels = { '': 'つなぐ', '=': '=', '*': '×', '^': '指数' }
  let current: Frame = $state(
    untrack(() => ({ ...initial, card: initial.tokens.find(numeric) ?? -1 })),
  )
  let back: Frame[] = $state([])
  let forward: Frame[] = $state([])
  let replacing = $state(false)
  let declaring = $state(false)
  let dialog = $state<HTMLDialogElement>()!
  let strip = $state<HTMLElement>()!
  let expression = $state<HTMLElement>()!
  let buttons: HTMLButtonElement[] = $state([])

  onMount(() => {
    dialog.showModal()
    if (startOnJoker && made.needs.length) {
      declaring = $prefs.keys
      jumpTo(pending[0] ?? made.needs[0])
    } else if (cursor >= 0) void reveal(cursor, true)
  })

  async function showNumber(_text: string, index: number) {
    await tick()
    if (expression) {
      const center = (index + 0.5) / Math.max(1, chosen.length)
      expression.scrollTo({ left: expression.scrollWidth * center - expression.clientWidth / 2 })
    }
  }
  async function reveal(card: number, focus = false) {
    await tick()
    const button = buttons[card]
    if (!strip || !button) return
    if (focus) button.focus({ preventScroll: true })
    const area = strip.getBoundingClientRect()
    const item = button.getBoundingClientRect()
    if (item.left < area.left + 12) strip.scrollBy({ left: item.left - area.left - 12 })
    if (item.right > area.right - 44) strip.scrollBy({ left: item.right - area.right + 44 })
  }
  function update(next: Frame) {
    back = [...back.slice(-31), current]
    forward = []
    current = next
    replacing = false
    sound('tap')
  }
  function history(redo = false) {
    const next = (redo ? forward : back).at(-1)
    if (!next) return
    back = redo ? [...back, current] : back.slice(0, -1)
    forward = redo ? forward.slice(0, -1) : [...forward, current]
    current = next
    replacing = false
  }
  function change(next: Token[], card = cursor) {
    // Declarations travel with the physical joker. Do not reuse a removed
    // joker's earlier declaration if that card is picked again later.
    const declared = { ...current.declared }
    for (const id of Object.keys(declared))
      if (!next.includes(Number(id))) delete declared[Number(id)]
    update({ tokens: next, declared, card })
  }
  function mark(card: number) {
    if (replacing && card !== cursor) change(exchange(tokens, cursor, card), card)
    else {
      replacing = false
      current = { ...current, card }
    }
  }
  function add(card: number) {
    if (replacing) change(exchange(tokens, cursor, card), card)
    else change(insertAfter(tokens, cursor, [card]), card)
  }
  function remove() {
    if (pos < 0) return
    change(without(tokens, cursor), chosen[pos + 1] ?? chosen[pos - 1] ?? -1)
  }
  function shift(by: number) {
    const other = chosen[pos + by]
    if (other === undefined) return
    change(exchange(tokens, cursor, other))
    void reveal(cursor)
  }
  function separate(symbol: Boundary) {
    if (!factors || symbol === marker) return
    const next = setBoundary(tokens, cursor, symbol)
    if (next) change(next, chosen[pos + 1] ?? cursor)
  }
  function movePart(next?: Token[]) {
    if (!next) return
    const ids = next.filter(numeric)
    change(next, next.includes(cursor) ? cursor : (ids[pos] ?? ids.at(-1) ?? -1))
    void reveal(current.card)
  }
  function atStart(values: Token[], id: number) {
    const i = values.indexOf(id)
    return i === 0 || !numeric(values[i - 1])
  }
  function jumpTo(card: number) {
    replacing = false
    mark(card)
    void reveal(card, true)
  }
  function declare(value: number) {
    if (wildcard < 0 || (leading && value === 0)) return
    const card = nextPending ?? cursor
    update({ tokens, declared: { ...current.declared, [cursor]: value }, card })
    if (declaring) {
      declaring = nextPending !== undefined
      void reveal(card, true)
    }
  }
  function keydown(event: KeyboardEvent) {
    if (!dialog?.open || event.defaultPrevented || event.isComposing) return
    if ((event.target as HTMLElement)?.closest('select,input')) return
    const key = event.key.toLowerCase()
    if (key === 'escape' && (replacing || declaring)) {
      replacing = false
      declaring = false
      event.preventDefault()
      return
    }
    if (!$prefs.keys) return
    if (!event.ctrlKey && !event.metaKey && !event.altKey) {
      if (key === 'v' && made.needs.length) {
        if (!event.repeat) {
          declaring = !declaring
          if (declaring) jumpTo(wildcard >= 0 ? cursor : (pending[0] ?? made.needs[0]))
        }
        event.preventDefault()
        return
      }
      const value = jokerValue(key)
      if (declaring && value != null) {
        if (!event.repeat) declare(value)
        event.preventDefault()
        return
      }
    }
    if (['Shift', 'Control', 'Meta', 'Alt'].includes(event.key)) return
    declaring = false
    if (event.ctrlKey || event.metaKey) {
      if (key !== 'z') return
      history(event.shiftKey)
    } else if (key === 'arrowleft' || key === 'arrowright') {
      const direction = key === 'arrowleft' ? -1 : 1
      const next = chosen[pos + direction]
      if (event.altKey && event.shiftKey) movePart(direction < 0 ? part?.earlier : part?.later)
      else if (event.altKey) shift(direction)
      else if (next !== undefined) {
        replacing = false
        mark(next)
      }
      void reveal(current.card, true)
    } else if (event.altKey) return
    else if (key === 'backspace') history()
    else if (key === 'delete') remove()
    else if (key === '=' || key === '*' || key === '^') separate(key)
    else if (/^[0-9atjqkx]$/.test(key) && !event.repeat) {
      const rank = key === '1' ? 'A' : key === '0' ? 'T' : key.toUpperCase()
      const next = remaining.find((i) => hand[i][0] === rank)
      if (next !== undefined) add(next)
    } else return
    event.preventDefault()
  }
  const hand = $derived(room.view.hands[room.me!])
  const settings = $derived(room.config.settings)
  const symbolsOnly = $derived(cardsOnly(settings))
  const factors = $derived(hasRule(settings, 'factors') && !symbolsOnly)
  const tokens = $derived(current.tokens)
  const cursor = $derived(current.card)
  const chosen = $derived(tokens.filter(numeric))
  const used = $derived(new Set(chosen))
  const remaining = $derived(order.filter((i) => !used.has(i) && hand[i]))
  const pos = $derived(chosen.indexOf(cursor))
  const made = $derived(draft(tokens, hand, current.declared, settings.base, symbolsOnly))
  const marker = $derived(boundary(tokens, cursor))
  const reverse = $derived(reverseNumber(tokens, cursor))
  const part = $derived(factors ? factorEdits(tokens, cursor) : undefined)
  const leading = $derived(atStart(tokens, cursor))
  const wildcard = $derived(made.needs.indexOf(cursor))
  const pending = $derived(
    made.needs.filter(
      (id) =>
        current.declared[id] === undefined || (current.declared[id] === 0 && atStart(tokens, id)),
    ),
  )
  const nextX = $derived(
    wildcard < 0 ? [] : [...made.needs.slice(wildcard + 1), ...made.needs.slice(0, wildcard)],
  )
  const nextPending = $derived(nextX.find((id) => pending.includes(id)))
  const canReplace = $derived(chosen.length > 1 || remaining.length > 0)
  $effect(() => {
    if (strip) void reveal(cursor)
  })
  const text = $derived(made.text)
  $effect(() => {
    if (expression && text) void showNumber(text, pos)
  })
</script>

<svelte:window onkeydown={keydown} onpointerdown={() => (declaring = false)} />

<dialog closedby="any" bind:this={dialog} aria-labelledby="edit-play" onclose={dismiss}>
  <div class="editor">
    <div class="spread">
      <h2 id="edit-play">{factors ? '札と式を編集' : '選んだ札を編集'}</h2>
      <button class="icon" aria-label="閉じる" onclick={() => dialog.close()}>
        <X size={20} />
      </button>
    </div>
    <TableLine {room} />
    <div class="summary" aria-live="polite">
      <div class="scroll num" bind:this={expression}>
        {#if tokens.length}<Expression text={made.text} />
        {:else}<small class="muted">下の手札から選んでください。</small>{/if}
      </div>
      {#if tokens.length}
        <small class="muted">
          場へ{made.count}枚{tokens.includes('=')
            ? ' ＋ 式' + (chosen.length - made.count) + '枚'
            : ''}
          {#if made.leadingZero}<b class="error">　先頭の0を変更してください。</b>
          {:else if made.needs.some((i) => current.declared[i] === undefined)}　Xの値を宣言
          {:else if !made.complete}　{tokens.at(-1) === '^' ? '指数' : '素因数'}を選択{/if}
        </small>
      {/if}
    </div>
    {#if chosen.length}
      <div class="scroll strip" role="group" aria-label="選んだ札" bind:this={strip}>
        {#each tokens as token, i (numeric(token) ? token : token + i)}
          {#if numeric(token)}
            <button
              bind:this={buttons[token]}
              class="bare card"
              class:marked={cursor === token}
              aria-pressed={cursor === token}
              onclick={() => mark(token)}
            >
              <Card card={hand[token]} size={40} />
              {#if made.needs.includes(token)}
                <span class="declared num">{current.declared[token] ?? '?'}</span>
              {/if}
            </button>
          {:else}
            <b class="num" class:accent={tokens[i - 1] === cursor}>{labels[token]}</b>
          {/if}
        {/each}
      </div>
      <div class="row tools">
        <button class="icon" aria-label="左へ動かす" disabled={pos <= 0} onclick={() => shift(-1)}>
          <ArrowLeft size={18} />
        </button>
        <button
          class="icon"
          aria-label="右へ動かす"
          disabled={pos + 1 >= chosen.length}
          onclick={() => shift(1)}
        >
          <ArrowRight size={18} />
        </button>
        <button
          disabled={!reverse}
          title="この数の札を逆順にする"
          onclick={() => reverse && change(reverse)}
        >
          逆順
        </button>
        <button
          class:marked={replacing}
          aria-pressed={replacing}
          disabled={!canReplace}
          onclick={() => (replacing = !replacing)}
        >
          差し替え
        </button>
        <button onclick={remove}>外す</button>
      </div>
      {#if wildcard >= 0}
        <div class="declare">
          <div class="spread">
            <b aria-live="polite">{pos + 1}枚目のXを宣言</b>
            {#if nextX.length}
              <button class="link" onclick={() => jumpTo(nextPending ?? nextX[0])}>次のXへ</button>
            {/if}
          </div>
          <div class="palette" role="group" aria-label="Xの値">
            {#each Array(14) as _, value}
              <button
                class="num"
                class:selected={current.declared[cursor] === value}
                disabled={value === 0 && leading}
                aria-pressed={current.declared[cursor] === value}
                aria-label={value + 'を宣言'}
                onclick={() => declare(value)}
              >
                {value}
              </button>
            {/each}
          </div>
          {#if declaring}
            <small class="accent">宣言中　0〜9 または T・J・Q・K　Escで解除</small>
          {:else if $prefs.keys}
            <small class="muted key">V キーでXを続けて宣言</small>
          {/if}
        </div>
      {:else if pending.length}
        <button onclick={() => jumpTo(pending[0])}>宣言が必要なXへ　残り{pending.length}枚</button>
      {/if}
      {#if factors}
        <div class="row tools symbols" role="group" aria-label="式の記号">
          <small>{pos + 1}枚目の後</small>
          {#each symbols as symbol}
            <button
              aria-pressed={marker === symbol}
              class:marked={marker === symbol}
              title={symbol === '=' && tokens.includes('=') ? '＝の位置を移す' : labels[symbol]}
              disabled={!setBoundary(tokens, cursor, symbol)}
              onclick={() => separate(symbol)}
            >
              {labels[symbol]}
            </button>
          {/each}
        </div>
        {#if part}
          <div class="row tools parts" role="group" aria-label="因数を編集">
            <small>{part.position + 1}番目の因数</small>
            {#if part.count > 1}
              <button
                class="icon"
                aria-label="指数ごと前の因数と交換"
                title="指数ごと前へ"
                disabled={!part.earlier}
                onclick={() => movePart(part?.earlier)}
              >
                <ArrowLeft size={16} />
              </button>
              <button
                class="icon"
                aria-label="指数ごと次の因数と交換"
                title="指数ごと後ろへ"
                disabled={!part.later}
                onclick={() => movePart(part?.later)}
              >
                <ArrowRight size={16} />
              </button>
            {/if}
            <button onclick={() => movePart(part?.remove)}>因数を外す</button>
          </div>
        {/if}
      {/if}
      {#if replacing || remaining.length || tokens.includes('=')}
        <div class="spread">
          {#if replacing}
            <small class="muted">{pos + 1}枚目と入れ替える札を選んでください。</small>
          {:else if remaining.length}
            <small class="muted">{pos + 1}枚目の後に手札を追加できます。</small>
          {/if}
          {#if tokens.includes('=')}
            <button class="link clear" onclick={() => change(chosen)}>記号を全解除</button>
          {/if}
        </div>
      {/if}
    {/if}
    {#if remaining.length}
      <div class="spread">
        <b>残りの札　{remaining.length}枚</b>
        <button
          class="link"
          disabled={replacing}
          onclick={() => change(insertAfter(tokens, cursor, remaining), remaining.at(-1)!)}
        >
          まとめて追加
        </button>
      </div>
      <div class="remaining" role="group" aria-label="残りの札">
        {#each remaining as card (card)}
          <button class="bare" onclick={() => add(card)}>
            <Card card={hand[card]} size={40} />
          </button>
        {/each}
      </div>
    {/if}
    <div class="spread footer">
      <div class="row">
        <button
          class="icon"
          aria-label="編集を戻す"
          disabled={!back.length}
          onclick={() => history()}
        >
          <Undo2 size={18} />
        </button>
        <button
          class="icon"
          aria-label="編集をやり直す"
          disabled={!forward.length}
          onclick={() => history(true)}
        >
          <Redo2 size={18} />
        </button>
      </div>
      <button
        class="primary"
        onclick={() => {
          accept({ tokens, declared: current.declared })
          dialog.close()
        }}
      >
        選択に反映
      </button>
    </div>
  </div>
</dialog>

<style>
  dialog {
    width: 560px;
  }
  .editor {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 12px;
  }
  .summary {
    padding: 8px 12px;
    background: var(--surface);
    border-radius: var(--radius);
  }
  .summary .num {
    font-size: var(--xl);
    line-height: 1.4;
    font-weight: 700;
  }
  .strip,
  .remaining {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 4px;
  }
  .strip {
    padding-block: 8px;
  }
  .card {
    flex-shrink: 0;
    position: relative;
  }
  .marked.card {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .declared {
    position: absolute;
    right: -4px;
    bottom: -4px;
    background: var(--accent-fill);
    color: var(--on-accent);
    font-size: var(--xs);
    min-width: 20px;
    border-radius: var(--radius);
  }
  .remaining {
    flex-wrap: wrap;
    max-height: 28dvh;
    overflow: auto;
  }
  .tools button {
    padding: 8px 12px;
    min-width: 44px;
  }
  .tools .marked {
    color: var(--accent);
    border-color: var(--accent);
    background: var(--subtle);
  }
  .tools.parts button {
    font-size: var(--sm);
    padding: 4px 8px;
    min-width: 36px;
    min-height: 36px;
  }
  .declare {
    display: grid;
    gap: 8px;
    font-size: var(--sm);
  }
  .palette {
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    gap: 4px;
  }
  .palette button {
    padding-inline: 0;
  }
  .palette button.selected {
    color: var(--accent);
    border-color: var(--accent);
    background: var(--subtle);
  }
  @media (pointer: coarse) {
    .key {
      display: none;
    }
  }
  .clear {
    margin-left: auto;
  }
  .footer {
    position: sticky;
    bottom: -24px;
    background: var(--bg);
    padding: 8px 0 24px;
    margin-bottom: -24px;
  }
  @media (max-width: 767px) {
    .symbols {
      gap: 4px;
    }
    .editor {
      gap: 8px;
    }
    .tools button {
      min-width: 40px;
      padding-inline: 8px;
    }
    .tools button.icon {
      width: 40px;
    }
    .footer {
      bottom: -16px;
      margin-bottom: -16px;
      padding-bottom: 16px;
    }
  }
</style>
