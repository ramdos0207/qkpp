<script lang="ts">
  import { onDestroy, tick } from 'svelte'
  import { prefs, toast } from '../../app'
  import { Redo2, Undo2 } from 'lucide-svelte'
  import { isClassic, type Settings } from '../types'
  import Felt from './Felt.svelte'
  import FieldCards from './FieldCards.svelte'
  import Seats from './Seats.svelte'
  import Equation from './Equation.svelte'
  import { equationFor, exponentFields } from './equation'
  import Expression from '../../play/Expression.svelte'
  import { cardSymbol, ranks } from '../../play/draft'
  import type { Player } from '../../play/api'
  import { handleJokerKey, jokerTarget, rankKey } from '../../play/keys'
  import HandCards from '../../play/HandCards.svelte'
  import Card from '../../Card.svelte'
  import type { EventView, Form, Field } from './types'
  export let view: EventView
  export let players: Player[] = []
  export let seat: number
  export let act: (form: Form) => Promise<unknown>
  export let preview: (form: Form) => Promise<unknown>
  export let busy = false
  export let side: import('svelte').Snippet | undefined = undefined
  export let personal = false
  export let settings: Settings | undefined = undefined
  export let remaining: number | undefined = undefined
  export let bank: number[] | undefined = undefined
  export let status = ''
  $: classic = !!settings && isClassic(settings)
  $: numbers = !!settings && !classic
  /** Seats to mark as bots, for example on a rated table. */
  export let bots: boolean[] = []
  function empty(id: string): Form {
    return { id, cards: {}, rows: {}, values: {}, declarations: {} }
  }
  let input = empty(view.actions.find((a) => a.inputs.length)?.id ?? 'play')
  let sorting = false,
    help: HTMLDialogElement,
    sortedHand: number[] = []
  let cardPointer = false
  let declaring: number | undefined
  let saved: Form[] = []
  let cycle = -1
  let turn = view.turnNumber
  function keep() {
    if (
      !used.length ||
      saved.length >= 3 ||
      saved.some((p) => JSON.stringify(p) === JSON.stringify(input))
    )
      return
    saved = [...saved, structuredClone(input)]
    cycle = -1
    clear()
  }
  function recall(i: number) {
    if (!saved[i] || !view.actions.some((a) => a.id === saved[i].id)) return
    cycle = i
    input = structuredClone(saved[i])
    target = Object.keys(input.cards).at(-1) ?? 'cards'
    update()
  }
  function reservations(plans: Form[], cards: EventView['hands'][number]) {
    const result = new Map<number, number[]>()
    for (const [i, p] of plans.entries())
      for (const id of Object.values(p.cards).flat()) {
        const j = cards.findIndex((c) => c.id === id)
        if (j >= 0) result.set(j, [...(result.get(j) ?? []), i + 1])
      }
    return result
  }
  $: reserved = reservations(saved, hand)
  let revision = view.revision
  $: if (revision !== view.revision) sync(view)
  function sync(next: EventView) {
    declaring = undefined
    const forward = next.revision > revision
    const changed = turn !== next.turnNumber
    turn = next.turnNumber
    revision = next.revision
    saved = forward
      ? saved.filter((p) =>
          Object.values(p.cards)
            .flat()
            .every((id) => next.hands[seat]?.some((c) => c.id === id)),
        )
      : []
    cycle = -1
    // A draw keeps the same turn and the same physical cards. A replay,
    // changed action or loss of a selected card invalidates the draft.
    undo = []
    redo = []
    submit = ''
    if (
      !forward ||
      changed ||
      !next.actions.some((a) => a.id === input.id) ||
      Object.values(input.cards)
        .flat()
        .some((id) => !next.hands[seat]?.some((c) => c.id === id))
    ) {
      input = empty(next.actions.find((a) => a.inputs.length)?.id ?? 'play')
      target = 'cards'
      last = structuredClone(input)
    } else if (Object.keys(input.cards).length) void tick().then(refresh)
  }
  let target = 'cards'
  $: hand = view.hands[seat] ?? []
  // Mark cards that reached the hand since the player's last turn ended. Card
  // ids are physical, so equal faces from different decks stay distinct.
  let known: Set<number> | null = null
  let turnStart: Set<number> | null = null
  let mine = false
  $: track(view)
  function track(v: EventView) {
    if (seat < 0) return
    const ids = new Set(v.hands[seat]?.flatMap((c) => (c.id == null ? [] : [c.id])) ?? [])
    const now = v.turn === seat && !v.ranks.length
    if (known === null) known = turnStart = ids
    else if (now && !mine) turnStart = ids
    else if (!now && mine) known = ids
    mine = now
  }
  $: received = new Map(
    hand.flatMap((c, i): [number, '引' | '受'][] =>
      c.id == null || known?.has(c.id) ? [] : [[i, turnStart?.has(c.id) ? '受' : '引']],
    ),
  )
  $: used = Object.values(input.cards).flat()
  $: fields = view.actions.find((a) => a.id === input.id)?.inputs ?? []
  $: selected =
    fields.find((f) => f.name === target && f.type === 'cards') ??
    fields.find((f) => f.type === 'cards')
  $: equation = numbers && settings ? equationFor(fields, input, symbol, settings.base) : undefined
  $: incomplete = !input.cards.cards?.length || !!equation?.hint
  $: controls = view.actions.filter((a) => a.inputs.length)
  function symbol(id: number) {
    return hand.find((c) => c.id === id)?.card ?? '?'
  }
  function decl(f: Field, id: number) {
    const card = symbol(id)
    return f.declaration && !/^\d+$/.test(card) && ranks.indexOf(card[0]) === f.declaration.rank
      ? f.declaration
      : null
  }
  let last = structuredClone(input)
  let undo: Form[] = [],
    redo: Form[] = []
  let refreshing = false,
    queued = false,
    disposed = false,
    submit = ''
  let board: HTMLElement
  onDestroy(() => {
    disposed = true
  })

  // Edits are local. Serialize previews and coalesce edits made in flight.
  // Only dispatch a shortcut against the enabled actions of the final form.
  async function refresh() {
    queued = true
    if (refreshing) return
    refreshing = true
    try {
      while (queued && !disposed) {
        queued = false
        await preview(structuredClone(input))
        await tick()
      }
    } finally {
      refreshing = false
    }
    if (!disposed && submit) trigger(submit)
  }
  function update(record = true) {
    declaring = undefined
    input = { ...input }
    for (const id of Object.keys(input.declarations))
      if (!Object.values(input.cards).flat().includes(+id)) delete input.declarations[+id]
    if (record) {
      undo = [...undo.slice(-99), last]
      redo = []
    }
    last = structuredClone(input)
    submit = ''
    void refresh()
  }
  function choose(id: number | null) {
    if (id == null || !selected || (busy && !refreshing)) return
    const existing = Object.keys(input.cards).find((k) => input.cards[k].includes(id))
    if (existing) input.cards[existing] = input.cards[existing].filter((c) => c !== id)
    else {
      // A new factor row may still be in flight when its first digit arrives.
      const key = queuedTarget() ?? selected.name
      const arr = input.cards[key] ?? []
      if (key === selected.name && arr.length >= (selected.max ?? 128)) return
      input.cards[key] = [...arr, id]
    }
    update()
  }
  function queuedTarget() {
    const match = /^factors\.(\d+)\.(base|exponent[23]?)$/.exec(target)
    return match && +match[1] < input.rows.factors && refreshing ? target : undefined
  }
  function row(f: Field, n: number) {
    const k = f.name
    input.rows[k] = n
    if (n < (f.rows ?? 0)) {
      for (const dict of [input.cards, input.values])
        for (const name of Object.keys(dict))
          if (name.startsWith(k + '.' + n + '.')) delete dict[name]
      target = n && equation ? 'factors.' + (n - 1) + '.base' : 'cards'
    } else
      target =
        k + '.' + (n - 1) + '.' + (f.fields?.find((field) => field.type === 'cards')?.name ?? '')
    update()
  }
  function restore(forward: boolean) {
    const previous = (forward ? redo : undo).pop()
    if (!previous) return
    if (forward) undo = [...undo, last]
    else redo = [...redo, last]
    input = previous
    target = Object.keys(input.cards).at(-1) ?? 'cards'
    update(false)
  }
  function clear() {
    input = empty(input.id)
    target = 'cards'
    update()
  }
  function trigger(id: string) {
    if (refreshing) {
      submit = id
      return
    }
    submit = ''
    if (busy || !view.actions.some((a) => a.id === id && a.enabled)) return
    if (id === 'play' && incomplete) return
    send(id)
  }
  function startDeclaration() {
    if (equation) {
      // The server hides the declaration for a lone X. Keep its value locally
      // until a second card or a factor makes this a numeric play.
      const ids = input.cards[target] ?? []
      const jokers = (cards: number[]) => cards.filter((id) => symbol(id) === 'X')
      declaring =
        jokerTarget(jokers(ids), input.declarations) ??
        jokerTarget(jokers(used), input.declarations)
      return
    }
    const declarations = Array.from(board.querySelectorAll<HTMLSelectElement>('select.declaration'))
    const next = declarations.find((el) => !el.value) ?? declarations[0]
    next?.focus()
  }
  function keydown(e: KeyboardEvent) {
    if (
      !$prefs.keys ||
      e.defaultPrevented ||
      e.repeat ||
      e.isComposing ||
      e.altKey ||
      (busy && !refreshing) ||
      seat < 0 ||
      !view.actions.length ||
      document.querySelector('dialog[open]')
    )
      return
    if (sorting) {
      if (e.key === 'Escape') sorting = false
      return
    }
    if (e.key === 'Tab' || e.key.startsWith('Arrow') || e.key === 'Home' || e.key === 'End')
      cardPointer = false
    const node = e.target as HTMLElement
    if (node?.closest('input,select,textarea,[contenteditable="true"],summary')) return
    const key = e.key.toLowerCase()
    if (declaring != null) {
      const leading = Object.values(input.cards).some((ids) => ids[0] === declaring)
      declaring = handleJokerKey(e, declaring, leading, (id, value) => {
        input.declarations[id] = value
        update()
      })
      if (e.defaultPrevented) return
    }
    if (e.ctrlKey || e.metaKey) {
      if (key !== 'z' && key !== 'y') return
      restore(e.shiftKey || key === 'y')
    } else if (
      (key === 'enter' || key === ' ') &&
      node?.closest('button,a') &&
      !(key === 'enter' && cardPointer && node.closest('.card-btn'))
    )
      return
    else if (key === $prefs.playKey.toLowerCase()) trigger(input.id)
    else if (key === $prefs.passKey.toLowerCase()) trigger('pass')
    else if (key === $prefs.drawKey.toLowerCase()) trigger('draw')
    else if (key === 'b') {
      if (e.shiftKey && saved.length) recall((cycle + 1) % saved.length)
      else if (!e.shiftKey) keep()
    } else if (key === 'escape') clear()
    else if (key === 'backspace') {
      const ids = selected && input.cards[selected.name]
      const id = ids?.at(-1) ?? used.at(-1)
      if (id != null) choose(id)
    } else if (key === 'v') startDeclaration()
    else if (key === '=' || key === '*' || key === '^') {
      const f = fields.find((f) => f.name === 'factors' && f.type === 'repeat')
      if (
        !f?.fields?.some((field) => field.name === 'base' && field.type === 'cards') ||
        !f.fields.some((field) => field.name === 'exponent' && field.type === 'cards')
      )
        return
      const n = input.rows.factors ?? f.rows ?? 0
      if (key === '^') {
        if (!n) return
        const prefix = 'factors.' + (n - 1) + '.'
        const next = exponentFields.find(
          (name) =>
            !input.cards[prefix + name]?.length &&
            f.fields?.some((field) => field.name === name && field.type === 'cards'),
        )
        if (next) target = prefix + next
      } else if (n < (f.max ?? 128)) row(f, n + 1)
    } else {
      const rank = rankKey(key)
      if (!rank || !selected) return
      const card = [
        ...sortedHand.filter((i) => !reserved.has(i)),
        ...sortedHand.filter((i) => reserved.has(i)),
      ]
        .map((i) => hand[i])
        .find((c) => c?.id != null && cardSymbol(c.card) === rank && !used.includes(c.id))
      if (card) choose(card.id)
      else toast('その札は残っていません。手札を確認してください。', true)
    }
    e.preventDefault()
  }
  function options(f: Field) {
    if (f.type === 'player')
      return view.names
        .map((label, value) => ({ label, value }))
        .filter((o) => view.players[o.value].active && o.value !== seat)
    return (f.options ?? []).map((o) =>
      typeof o === 'number' ? { label: String(o), value: o } : o,
    )
  }
  function send(id: string) {
    if (id !== input.id && view.actions.find((a) => a.id === id)?.inputs.length) {
      input = empty(id)
      target = 'cards'
      update()
      return
    }
    const payload = input.id === id ? structuredClone(input) : empty(id)
    // A conditional input may have disappeared while the user was editing.
    const visible = new Set(fields.map((f) => f.name))
    for (const dict of [payload.cards, payload.values, payload.rows]) {
      for (const key of Object.keys(dict)) if (!visible.has(key)) delete dict[key]
    }
    for (const key of Object.keys(payload.declarations)) {
      if (!fields.some((f) => payload.cards[f.name]?.includes(+key) && decl(f, +key)))
        delete payload.declarations[+key]
    }
    if (id === 'pass' && $prefs.confirmPass && !confirm('この手番をパスしますか？')) return
    if (id === 'play' && $prefs.confirmPlay && !confirm('選んだ札を出しますか？')) return
    void act(payload)
  }
  $: lines = view.log.reduce((lines: string[], m, i) => {
    const prev = view.log[i - 1]
    if (prev?.seat === m.seat && prev.turn === m.turn && prev.joinNext)
      lines[lines.length - 1] += m.text
    else lines.push(view.names[m.seat] + ':' + m.text)
    return lines
  }, [])
  function downloadLog() {
    const url = URL.createObjectURL(
      new Blob([lines.join('\n') + '\n'], { type: 'text/plain;charset=utf-8' }),
    )
    const link = document.createElement('a')
    link.href = url
    link.download = '数譜.txt'
    link.click()
    setTimeout(() => URL.revokeObjectURL(url), 1000)
  }
</script>

<svelte:window
  on:keydown={keydown}
  on:blur={() => (declaring = undefined)}
  on:pointerdown={(e) => {
    declaring = undefined
    cardPointer = e.target instanceof Element && !!e.target.closest('.card-btn')
  }}
/>

{#snippet picked(f: Field, caption = f.label)}
  {#each input.cards[f.name] ?? [] as id, index}
    {@const declare = decl(f, id) ?? (equation && symbol(id) === 'X' ? { min: 0, max: 13 } : null)}
    <span class="choice">
      <button
        class="pick"
        aria-label={symbol(id) + 'を外す'}
        disabled={busy && !refreshing}
        on:click={() => choose(id)}
      >
        <Card card={symbol(id)} size={28} />
      </button>
      {#if declare}
        <label class="declare" class:declaring={declaring === id}>
          <span>{equation ? caption : symbol(id)}の宣言</span>
          <select
            aria-label={caption + 'の' + (index + 1) + '枚目の宣言'}
            class="declaration"
            disabled={busy}
            value={input.declarations[id] ?? ''}
            on:change={(e) => {
              if (e.currentTarget.value === '') delete input.declarations[id]
              else input.declarations[id] = +e.currentTarget.value
              update()
            }}
          >
            <option value="">選択</option>
            {#each Array.from({ length: Math.min(256, declare.max - declare.min + 1) }, (_, i) => i + declare.min) as n}<option
                value={n}
                disabled={equation && index === 0 && n === 0}
              >
                {n}
              </option>{/each}
          </select>
        </label>
      {/if}
    </span>
  {/each}
{/snippet}

<div class="board" bind:this={board}>
  <div class="stack play">
    <Felt {personal} {view} {seat} {settings} {remaining} {status} />
    {#if seat >= 0}
      <section aria-label="手札と操作" class="stack">
        {#each view.displays.filter((d) => d.position === 'hand') as d}<strong>
            {d.label ?? ''}
            {d.value ?? ''}
          </strong>{/each}
        {#if !view.ranks.length && hand.every((c) => c.id != null)}
          <HandCards
            hand={hand.map((c) => c.card)}
            handVersion={view.revision}
            syncing={busy && !refreshing}
            indices={used.map((id) => hand.findIndex((c) => c.id === id)).filter((i) => i >= 0)}
            {reserved}
            {received}
            {classic}
            bind:sorting
            bind:sortedHand
            select={(i) => choose(hand[i].id)}
            help={() => help.showModal()}
          />
          <dialog closedby="any" bind:this={help} aria-label="手札の操作">
            <h2>手札の操作</h2>
            <p>
              札を選ぶと順番が付きます。もう一度選ぶと外れます。複数の入力欄があるときは先に欄を選んでください。
            </p>
            {#if equation && fields.some((f) => f.name === 'factors')}
              <p>
                合成数を出すときは「因数を追加」を押し、底を手札から選びます。指数を重ねるには、札を選ぶたびに右上の「指数」を押します。指数は省略できます。
              </p>
              {#if $prefs.keys}<p>＝ で分解を始め、* で次の因数、^ で指数に移ります。</p>{/if}
            {/if}
            {#if $prefs.keys}
              {#if equation}
                <p>
                  Xを選び、Vの後に0〜9・A・T・J・Q・Kを押すと値を指定できます。Escで宣言を取り消します。
                </p>
              {/if}
              <p>
                数字・A T J Q K X で選択。1 は A、0 は T です。Backspace で末尾を外し、Esc
                で選び直せます。Ctrl+Z で戻し、Ctrl+Shift+Z で進めます。
              </p>
              <p>
                Bで手を3つまで控え、Shift＋Bで順に戻せます。札が手元に残っていれば次の手番にも使えます。
              </p>
              <p>
                {$prefs.playKey} で確定。{#if view.actions.some((a) => a.id === 'draw')}{$prefs.drawKey}
                  でドロー。{/if}{#if view.actions.some((a) => a.id === 'pass')}{$prefs.passKey} でパス。{/if}
              </p>
            {/if}
            <button on:click={() => help.close()}>閉じる</button>
          </dialog>
        {:else}
          <div class="cards">
            {#each hand as c}<Card card={c.card} size={44} />{/each}
          </div>
        {/if}
      </section>
    {/if}
    {#if controls.length > 1}
      <div class="row">
        {#each controls as a}<button
            aria-pressed={input.id === a.id}
            disabled={busy}
            on:click={() => {
              input = empty(a.id)
              target = 'cards'
              update()
            }}
          >
            {a.label}の入力
          </button>{/each}
      </div>
    {/if}

    {#if equation && selected && settings}
      <div class="row compose">
        <Equation
          {equation}
          {selected}
          base={settings.base}
          {busy}
          focus={(key) => (target = key)}
          {row}
        />
        {#if used.length}
          <div class="row picks" role="group" aria-label="選んだ札">
            {@render picked(equation.left.field)}
            {#each equation.terms as term, i}
              {@render picked(term.base.field, '因数' + (i + 1) + 'の底')}
              {#each term.levels as level, j}
                {@render picked(
                  level.field,
                  '因数' + (i + 1) + 'の指数' + (j ? j + 1 + '段目' : ''),
                )}
              {/each}
            {/each}
            {#if equation.terms.length}
              <strong class="preview scroll" aria-live="polite">
                <Expression text={equation.text} />
              </strong>
            {/if}
          </div>
        {/if}
        {#if declaring != null}
          <small class="accent" role="status">Xの値を入力　0〜9・A・T・J・Q・K　Escで解除</small>
        {:else if equation.hint && (used.length || equation.terms.length)}
          <small class="muted">{equation.hint}</small>
        {:else if used.length === 1 && input.declarations[used[0]] != null && !equation.terms.length}
          <small class="muted">Xを1枚だけ出すときは宣言を使いません。</small>
        {/if}
      </div>
    {:else}
      {#each fields as f}
        <div class="row">
          {#if f.type === 'repeat'}
            <button
              disabled={busy || (f.rows ?? 0) >= (f.max ?? 128)}
              on:click={() => row(f, (f.rows ?? 0) + 1)}
            >
              {f.label ?? f.name}を追加
            </button>
            {#if f.rows}<button disabled={busy} on:click={() => row(f, (f.rows ?? 0) - 1)}>
                最後の行を削除
              </button>{/if}
          {:else if f.type === 'cards'}
            <button
              class:chosen={selected === f}
              aria-pressed={selected === f}
              on:click={() => (target = f.name)}
            >
              {f.label ?? f.name}　{input.cards[f.name]?.length ?? 0}枚
            </button>
            {@render picked(f)}
          {:else if f.type === 'player' || f.type === 'select'}
            <label>
              {f.label ?? f.name}<select
                disabled={busy}
                value={input.values[f.name] ?? ''}
                on:change={(e) => {
                  if (e.currentTarget.value === '') delete input.values[f.name]
                  else input.values[f.name] = +e.currentTarget.value
                  update()
                }}
              >
                <option value="">選択</option>
                {#each options(f) as o}<option value={o.value}>{o.label}</option>{/each}
              </select>
            </label>
          {:else if f.type === 'checkbox'}
            <label>
              <input
                type="checkbox"
                disabled={busy}
                checked={!!input.values[f.name]}
                on:change={(e) => {
                  input.values[f.name] = +e.currentTarget.checked
                  update()
                }}
              />{f.label ?? f.name}
            </label>
          {:else}
            <label>
              {f.label ?? f.name}<input
                type="number"
                min={f.min}
                max={f.max}
                value={input.values[f.name]}
                on:change={(e) => {
                  if (!e.currentTarget.value) delete input.values[f.name]
                  else input.values[f.name] = e.currentTarget.valueAsNumber
                  update()
                }}
              />
            </label>
          {/if}
        </div>
      {/each}
    {/if}
    <div
      class="row actionbar"
      class:standard={settings && view.actions.length > 0}
      aria-live="polite"
    >
      <div class="row actions">
        {#each view.displays.filter((d) => d.position === 'actions') as d}<strong>
            {d.label ?? ''}
            {d.value ?? ''}
          </strong>{/each}
        {#each view.actions as a, i}
          {@const key =
            a.id === 'play'
              ? $prefs.playKey
              : a.id === 'pass'
                ? $prefs.passKey
                : a.id === 'draw'
                  ? $prefs.drawKey
                  : ''}
          <button
            class:primary={i === 0}
            disabled={busy || !a.enabled || (a.id === 'play' && incomplete)}
            on:click={() => send(a.id)}
          >
            {a.label ?? a.id}
            {#if key && $prefs.keys}<kbd aria-hidden="true">
                {key === 'Enter' ? key : key.toUpperCase()}
              </kbd>{/if}
          </button>
        {/each}
      </div>
      {#if controls.length}
        <div class="row edits">
          <button
            class="icon"
            aria-label="選択を戻す"
            title="選択を戻す"
            disabled={!undo.length || (busy && !refreshing)}
            on:click={() => restore(false)}
          >
            <Undo2 size={18} />
          </button>
          <button
            class="icon"
            aria-label="選択を進める"
            title="選択を進める"
            disabled={!redo.length || (busy && !refreshing)}
            on:click={() => restore(true)}
          >
            <Redo2 size={18} />
          </button>
          {#if used.length}
            <button disabled={(busy && !refreshing) || saved.length >= 3} on:click={keep}>
              手を控える
            </button>
          {/if}
          {#if used.length || Object.values(input.rows).some(Boolean)}<button
              disabled={busy && !refreshing}
              on:click={clear}
            >
              選び直す
            </button>{/if}
        </div>
      {/if}
    </div>
    {#if saved.length && !view.ranks.length}
      <div role="group" aria-label="控えた手" class="row">
        {#each saved as plan, i}
          <button
            disabled={(busy && !refreshing) || !view.actions.some((a) => a.id === plan.id)}
            on:click={() => recall(i)}
          >
            控え{i + 1}　{Object.values(plan.cards)
              .map((ids) => ids.map((id) => cardSymbol(symbol(id))).join(''))
              .join(' ')}
          </button>
          <button
            aria-label={'控え' + (i + 1) + 'を削除'}
            on:click={() => (saved = saved.filter((_, j) => j !== i))}
          >
            ×
          </button>
        {/each}
      </div>
    {/if}
  </div>
  <aside aria-label="対局情報" class="stack">
    <Seats {view} {players} {seat} {bots} {bank} {remaining} {status} />
    <div class="stack records">
      {#if view.field.length > 1}
        <details>
          <summary>場の履歴（直前までの{view.field.length - 1}手）</summary>
          <div class="history">
            {#each view.field.slice(0, -1).reverse() as play}
              <div>
                {#if play.seat != null}<b>{view.names[play.seat]}</b>{/if}
                <FieldCards {play} {numbers} small />
              </div>
            {/each}
          </div>
        </details>
      {/if}
      {#if view.deck.some((c) => c !== '?')}
        <details>
          <summary>山札の順番</summary>
          <div class="cards">
            {#each view.deck as card}<Card {card} size={36} />{/each}
          </div>
        </details>
      {/if}
      {#if lines.length}
        <section class="stack score">
          <h2>数譜</h2>
          <div class="num lines" role="log" aria-label="対局中の数譜">
            {#each [...lines].reverse() as line}<div>{line}</div>{/each}
          </div>
          <div class="row">
            <button
              on:click={async () => {
                try {
                  await navigator.clipboard.writeText(lines.join('\n'))
                  toast('数譜をコピーしました。')
                } catch {
                  toast('コピーできません。数譜を書き出してください。', true)
                }
              }}
            >
              数譜をコピー
            </button>
            <button on:click={downloadLog}>数譜を書き出す</button>
          </div>
        </section>
      {/if}
      {@render side?.()}
    </div>
  </aside>
</div>

<style>
  .cards {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    align-items: center;
  }
  .board {
    display: grid;
    grid-template-columns: minmax(0, 1fr) clamp(240px, 28%, 336px);
    gap: 24px;
    align-items: start;
  }
  aside {
    grid-column: 2;
    grid-row: 1;
    font-size: var(--sm);
  }
  .play {
    grid-column: 1;
    grid-row: 1;
  }
  .play,
  .records {
    gap: 12px;
  }
  .play section,
  .compose {
    gap: 8px;
  }
  .compose {
    background: var(--surface);
    padding: 12px;
    border-radius: var(--large-radius);
  }
  .picks {
    gap: 4px;
  }
  .preview {
    padding-inline: 8px;
    line-height: 1.4;
    font-size: var(--lg);
  }
  .choice,
  .declare {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    max-width: 100%;
  }
  .declare {
    flex-direction: column;
    line-height: 1.4;
    font-weight: 700;
    font-size: var(--xs);
  }
  .declare select {
    min-height: 36px;
    padding: 4px 8px;
    width: auto;
  }
  .declaring select {
    border-color: var(--accent);
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .actionbar {
    justify-content: space-between;
  }
  .standard {
    position: sticky;
    bottom: 0;
    background: var(--bg);
    padding-block: 4px;
    z-index: 1;
  }
  .play :global(button),
  .play select {
    scroll-margin-bottom: 8rem;
  }
  .actionbar:has(.actions:empty):not(:has(.edits)),
  .actions:empty {
    display: none;
  }
  kbd {
    font: inherit;
    font-size: var(--xs);
    border: 1px solid currentColor;
    padding-inline: 4px;
    border-radius: var(--radius);
  }
  .edits button:not(.icon) {
    padding-inline: 8px;
  }
  .score {
    gap: 8px;
  }
  .score h2 {
    font-size: var(--md);
  }
  .records details > :not(summary) {
    margin-top: 8px;
  }
  .records details > .cards,
  .history {
    max-height: 240px;
    overflow: auto;
  }
  .records button {
    padding: 4px 8px;
    min-height: 36px;
  }
  @media (max-width: 767px) {
    .board {
      grid-template-columns: minmax(0, 1fr);
      gap: 8px;
    }
    aside {
      display: contents;
    }
    .play {
      grid-row: 2;
      gap: 8px;
    }
    .records {
      grid-row: 3;
      margin-top: 8px;
    }
    .compose {
      padding: 8px;
    }
    .standard {
      display: contents;
    }
    .standard .actions {
      position: sticky;
      bottom: 0;
      z-index: 1;
      background: var(--bg);
      padding-block: 4px;
    }
    kbd {
      display: none;
    }
  }
  button.pick {
    display: inline-flex;
    background: none;
    border: 0;
    padding: 0;
    min-width: 32px;
    min-height: 44px;
  }
  .pick:disabled {
    opacity: 1;
  }
  .chosen {
    color: var(--accent);
    font-weight: 700;
    border-color: var(--accent);
  }
  .lines {
    background: var(--surface);
    border-radius: var(--radius);
    padding: 8px 12px;
    max-height: 14rem;
    overflow: auto;
    white-space: nowrap;
  }
</style>
