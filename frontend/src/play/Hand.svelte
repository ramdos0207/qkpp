<script lang="ts">
  import { BookmarkPlus, CornerUpLeft, CornerUpRight, Keyboard, X } from '@lucide/svelte'
  import { onMount, tick } from 'svelte'
  import {
    handleJokerKey,
    isButtonActivation,
    isEditableTarget,
    jokerTarget,
    rankKey,
  } from './keys'
  import HandCards from './HandCards.svelte'
  import HandHelpDialog from './HandHelpDialog.svelte'
  import HandNotationDialog from './HandNotationDialog.svelte'
  import { online, prefs, sound, toast } from '../app'
  import { hasRule, isClassic, type Action, type Candidate, type View } from '../rules/types'
  import { cardsOnly } from './mode'
  import { arrivals } from './arrivals'
  import type { Exercise } from './local'
  import type { Active, Send } from './api'
  import {
    beatsField,
    compose,
    canSeparate,
    draft,
    numeric,
    without,
    type Declared,
    type Token,
  } from './draft'
  import Expression from './Expression.svelte'
  import SelectionEditor from './SelectionEditor.svelte'
  import JokerValues from './JokerValues.svelte'
  import type { Selection } from './sequence'
  import { reservations, afterPlay, type Plan, type Submission } from './plans'

  interface Props {
    initialAction?: Action
    exercise?: Exercise
    room: Active
    busy: boolean
    send: Send
    localHints?: () => Promise<Candidate[]>
    heading?: string
  }

  let { initialAction, exercise, room, busy, send, localHints, heading = '手札' }: Props = $props()

  let tokens: Token[] = $state([])
  let declared: Declared = $state({})
  let declaring = $state<number>()
  let saved: Plan[] = $state([])
  type Edit = Selection & { saved: Plan[] }
  let back: Edit[] = $state([])
  let forward: Edit[] = $state([])
  let pending: Submission | undefined
  let cards = $state<HandCards>()
  let sorting = $state(false)
  let lastHand: string[] = []
  let lastIndex = -1
  let handVersion = $state(0)
  let advising = $state(false)
  let advice: Candidate[] = $state([])
  let advisedAt = $state(-1)
  let options = $state<HandHelpDialog>()!
  let editing = $state(false)
  let startOnJoker = $state(false)
  function openEditor(jokers = false) {
    startOnJoker = jokers
    editing = true
  }
  let summary = $state<HTMLDivElement>()!
  let notation = $state<HandNotationDialog>()!
  let keyboardNavigation = $state(false)
  async function revealEnd(_text: string) {
    await tick()
    if (summary) summary.scrollTo({ left: summary.scrollWidth })
  }
  function accept(selection: Selection) {
    remember()
    tokens = selection.tokens
    declared = selection.declared
    sorting = false
  }
  function declare(next: Declared) {
    remember()
    declared = next
  }

  async function hints() {
    if (disabled || advising || !localHints) return
    advising = true
    const index = view.log.length
    const version = handVersion
    try {
      const next = await localHints()
      if (version !== handVersion || index !== view.log.length) return
      advice = next
      advisedAt = index
    } catch (e) {
      toast((e as Error).message, true)
    } finally {
      advising = false
    }
  }
  onMount(() => {
    if (initialAction?.type === 'play') choose(initialAction)
  })
  function choose(action: Action) {
    try {
      const selection = compose(hand, action)
      accept(selection)
    } catch (e) {
      toast((e as Error).message, true)
    }
  }
  function checkHand(state: View, owner: number) {
    const next = state.hands[owner]
    const index = state.log.length
    // A penalty leaves the old cards in place. Identical cards can also be
    // replaced in another tab. Comparing the card strings alone misses both.
    const spent =
      lastIndex < 0
        ? []
        : state.log
            .slice(lastIndex)
            .filter((move) => move.seat === owner && move.action.type === 'play')
    if (spent.length || index < lastIndex || !lastHand.every((c, i) => next[i] === c)) {
      saved =
        pending?.index === lastIndex && spent.length === 1 && spent[0] === state.log[lastIndex]
          ? afterPlay(saved, lastHand, next, spent[0], pending)
          : []
      handVersion++
      resetEdits()
      sorting = false
      advisedAt = -1
      advice = []
      editing = false
      notation?.close()
    }
    if (lastIndex !== index) pending = undefined
    lastIndex = index
    lastHand = next
  }
  function select(i: number) {
    remember()
    if (tokens.includes(i)) {
      tokens = without(tokens, i)
      delete declared[i]
    } else tokens = [...tokens, i]
    sound('tap')
  }
  function op(sym: '=' | '*' | '^') {
    if (!canSeparate(tokens, sym)) return
    remember()
    tokens = [...tokens, sym]
  }
  // History covers edits to this hand only, never an action sent to the
  // table. Token lists and plans are immutable, declarations are editable.
  function snapshot(): Edit {
    return { tokens, declared: { ...declared }, saved }
  }
  function remember() {
    back = [...back.slice(-31), snapshot()]
    forward = []
  }
  function restoreEdit(redo = false) {
    const edit = (redo ? forward : back).at(-1)
    if (!edit) return
    const previous = snapshot()
    back = redo ? [...back, previous] : back.slice(0, -1)
    forward = redo ? forward.slice(0, -1) : [...forward, previous]
    tokens = edit.tokens
    declared = edit.declared
    saved = edit.saved
    sorting = false
  }
  function resetEdits() {
    back = []
    forward = []
    clear()
  }
  function cancelSelection() {
    if (!tokens.length) return
    remember()
    clear()
  }
  function clear() {
    declaring = undefined
    tokens = []
    declared = {}
  }
  function removeFormula() {
    remember()
    const main = tokens.slice(0, tokens.indexOf('='))
    for (const i of made.needs) if (!main.includes(i)) delete declared[i]
    tokens = main
  }
  function keep() {
    if (!tokens.length || saved.length >= 3 || alreadySaved) return
    remember()
    saved = [...saved, { tokens: [...tokens], declared: { ...declared }, text: made.text }]
    clear()
  }
  function restore(s: Plan) {
    if (saved[chosenPlan] === s) return
    remember()
    sorting = false
    tokens = [...s.tokens]
    declared = { ...s.declared }
  }
  function backspace() {
    if (!tokens.length) return
    remember()
    const last = tokens[tokens.length - 1]
    if (numeric(last)) delete declared[last]
    tokens = tokens.slice(0, -1)
  }
  async function act(type: 'play' | 'draw' | 'pass') {
    if (
      (type === 'pass' && !canPass) ||
      disabled ||
      (type === 'play' && !playable) ||
      (type === 'draw' && !canDraw)
    )
      return
    if (
      type === 'play' &&
      $prefs.confirmPlay &&
      !confirm(made.text.replaceAll('*', ' × ') + ' を出しますか？')
    )
      return
    if (type === 'pass' && $prefs.confirmPass && !confirm('この手番をパスしますか？')) return
    const action: Action = type === 'play' ? made.action : { type }
    const submitted = await submit(action)
    if (submitted && exercise?.feedback && type === 'play') resetEdits()
  }
  async function submit(action: Action) {
    const sent = { index: view.log.length, action, indices: [...indices] }
    if (saved.length && !exercise && action.type === 'play') pending = sent
    const ok = await send('action', { index: sent.index, action })
    if (!ok && pending === sent) pending = undefined
    return ok
  }
  function keydown(e: KeyboardEvent) {
    if (e.key === 'Tab' || e.key.startsWith('Arrow') || e.key === 'Home' || e.key === 'End')
      keyboardNavigation = true
    if (
      !$prefs.keys ||
      e.defaultPrevented ||
      e.isComposing ||
      e.repeat ||
      document.querySelector('dialog[open]:not([data-trial])')
    )
      return
    if (isEditableTarget(e)) return
    const key = e.key.toLowerCase()
    if (e.altKey) return
    if (sorting) {
      if (key === 'escape') sorting = false
      return
    }
    if (declaring != null) {
      const leading = !numeric(tokens[tokens.indexOf(declaring) - 1])
      declaring = handleJokerKey(e, declaring, leading, (id, value) =>
        declare({ ...declared, [id]: value }),
      )
      if (e.defaultPrevented) return
    }
    if (e.ctrlKey || e.metaKey) {
      if (key === 'z' || key === 'y') {
        e.preventDefault()
        restoreEdit(e.shiftKey || key === 'y')
      }
      return
    }
    if (isButtonActivation(e, !keyboardNavigation)) return
    if (key === $prefs.playKey.toLowerCase()) void act('play')
    else if (key === $prefs.passKey.toLowerCase()) void act('pass')
    else if (key === $prefs.drawKey.toLowerCase()) void act('draw')
    else if (key === 'v' && jokerKey && !symbolsOnly)
      declaring = jokerTarget(
        indices.filter((id) => hand[id] === 'X'),
        declared,
      )
    else if (key === 'b' && planKey) {
      if (!e.shiftKey) keep()
      else if (saved.length) restore(saved[(chosenPlan + 1) % saved.length])
    } else if (key === 'escape') cancelSelection()
    else if (key === 'backspace') backspace()
    else if (allowFactors && (key === '=' || key === '*' || key === '^')) op(key)
    else if (rankKey(key)) {
      const rank = rankKey(key)
      const next = preferred.find((i) => hand[i][0] === rank && !indices.includes(i))
      if (next !== undefined) select(next)
      else toast('その札は残っていません。手札を確認してください。', true)
    } else return
    e.preventDefault()
  }
  const reserved = $derived(reservations(saved))
  const overlap = $derived([...reserved.values()].filter((slots) => slots.length > 1).length)
  const view = $derived(room.view)
  const seat = $derived(room.me!)
  const mine = $derived(seat === view.turn && !room.paused)
  const hand = $derived(view.hands[seat])
  const received = $derived(arrivals(view.log, room.practiceFrom || 0, seat, hand.length))
  const settings = $derived(room.config.settings)
  const classic = $derived(isClassic(settings))
  const symbolsOnly = $derived(cardsOnly(settings))
  const allowFactors = $derived(!symbolsOnly && hasRule(settings, 'factors'))
  const drawEnabled = $derived((exercise?.draw ?? true) && hasRule(settings, 'draw'))
  const canPass = $derived(exercise?.pass ?? true)
  const canDraw = $derived(drawEnabled && !view.noDraw && !view.drew && view.remaining > 0)
  $effect.pre(() => {
    checkHand(view, seat)
  })
  const made = $derived(draft(tokens, hand, declared, settings.base, symbolsOnly))
  const indices = $derived(tokens.filter(numeric))
  const soloValue = $derived(!symbolsOnly && made.text === 'X' ? declared[indices[0]] : undefined)
  const preview = $derived(
    soloValue == null ? made.text : soloValue.toString(settings.base).toUpperCase(),
  )
  $effect(() => {
    if (summary && preview) void revealEnd(preview)
  })
  const factors = $derived(tokens.includes('='))
  const preferred = $derived(cards?.preferredOrder() ?? [])
  const chosenPlan = $derived(
    saved.findIndex(
      (s) =>
        s.tokens.length === tokens.length &&
        s.tokens.every((t, i) => t === tokens[i] && (!numeric(t) || declared[t] === s.declared[t])),
    ),
  )
  const alreadySaved = $derived(chosenPlan >= 0)
  const assigned = $derived(
    [$prefs.playKey, $prefs.passKey, $prefs.drawKey].map((key) => key.toLowerCase()),
  )
  const planKey = $derived($prefs.keys && !assigned.includes('b'))
  const jokerKey = $derived($prefs.keys && !assigned.includes('v'))
  const required = $derived(hasRule(settings, 'sameCount') ? view.field?.cards.length : undefined)
  const mismatched = $derived(!!required && required !== made.count)
  const unbeatableJoker = $derived(view.field?.value === 'X' && !hasRule(settings, 'jokerCut'))
  const weak = $derived(
    !!view.field &&
      !symbolsOnly &&
      hasRule(settings, 'numberOrder') &&
      made.complete &&
      !mismatched &&
      (unbeatableJoker ||
        !beatsField(made.text === 'X' ? 'X' : made.decimal, view.field.value, view.revolution)),
  )
  const playable = $derived(made.complete && (exercise?.feedback || (!mismatched && !weak)))
  const disabled = $derived(!mine || busy || (!exercise?.offline && !localHints && !$online))
</script>

<svelte:window
  onkeydown={keydown}
  onblur={() => (declaring = undefined)}
  onpointerdown={() => {
    declaring = undefined
    keyboardNavigation = false
  }}
/>

<section class="composer" aria-label="手札と操作">
  <div class="bar">
    <div class="preview">
      <div class="expression" aria-live="polite">
        {#if tokens.length}
          <div class="calculation">
            <div class="scroll num" bind:this={summary}><Expression text={preview} /></div>
            <small class="muted num">
              {made.count}枚{factors
                ? ' + 式 ' + (indices.length - made.count) + '枚'
                : ''}　残り{hand.length - indices.length}枚
            </small>
          </div>
          <small class="muted">
            {#if $prefs.decimal && settings.base !== 10 && made.complete && !symbolsOnly && made.text !== 'X'}
              <span class="num">（10進数 {made.decimal}）</span>
            {/if}
            {#if declaring != null}
              <span class="accent" role="status">
                {indices.indexOf(declaring) + 1}枚目のXを宣言　0〜9・A・T・J・Q・K　Escで解除
              </span>
            {:else if soloValue != null}Xを1枚だけ出すときは宣言を使いません。
            {:else if made.leadingZero}<span class="error">先頭の0を変更してください。</span>
            {:else if made.needs.some((i) => declared[i] === undefined)}　Xの値を宣言
            {:else if factors && !made.complete}　{tokens.at(-1) === '^' ? '指数' : '素因数'}を選択
            {:else if mismatched}　{$prefs.smartHints ? '場は' + required + '枚' : '枚数が違います'}
            {:else if weak && unbeatableJoker}　Xには返せません
            {:else if weak}　{view.field?.value === 'X'
                ? 'Xのみ出せます'
                : view.revolution
                  ? '場より小さく'
                  : '場より大きく'}
            {:else if hasRule(settings, 'jokerCut') && made.text === 'X'}
              {#if view.singleJokers === 2}<span class="error">
                  この手でXの1枚出しが3回続くため、失格になります。
                </span>
              {:else if $prefs.smartHints}出すとすぐ場が流れます。{/if}
            {/if}
          </small>
        {:else if $prefs.smartHints && mine && required && required > hand.length}
          <small class="muted">
            場は{required}枚です。{canDraw
              ? '1枚引くかパスできます。'
              : '枚数が足りません。パスしてください。'}
          </small>
        {/if}
      </div>
      <div class="row tools">
        <button class="edit" onclick={() => openEditor()}>
          {allowFactors ? '札と式を編集' : '選んだ札を編集'}
        </button>
        <button
          class="icon"
          aria-label="手を控える"
          title={alreadySaved
            ? 'この手は控えています'
            : saved.length >= 3
              ? '手は3つまで控えられます'
              : '手を控えて選択を解除' + (planKey ? '（B）' : '')}
          disabled={!tokens.length || alreadySaved || saved.length >= 3}
          onclick={keep}
        >
          <BookmarkPlus size={20} />
        </button>
        <button
          class="icon"
          aria-label="数譜入力"
          title="数譜入力"
          onclick={() => notation.open(tokens, declared)}
        >
          <Keyboard size={20} />
        </button>
        <button
          class="icon"
          disabled={!back.length}
          aria-label="1つ戻す"
          title="選択を1つ戻す"
          onclick={() => restoreEdit()}
        >
          <CornerUpLeft size={20} />
        </button>
        <button
          class="icon"
          disabled={!forward.length}
          aria-label="選択をやり直す"
          title="選択をやり直す"
          onclick={() => restoreEdit(true)}
        >
          <CornerUpRight size={20} />
        </button>
        <button
          class="icon"
          disabled={!tokens.length}
          aria-label="選択を解除"
          title="選択を解除"
          onclick={cancelSelection}
        >
          <X size={20} />
        </button>
      </div>
    </div>
  </div>
  {#if made.needs.length || soloValue != null}
    <JokerValues {hand} {tokens} {declared} change={declare}>
      {#if made.needs.length > 1}
        <button class="link" onclick={() => openEditor(true)}>Xをまとめて宣言</button>
      {/if}
    </JokerValues>
  {/if}
  <HandCards
    {heading}
    {hand}
    {handVersion}
    {classic}
    {indices}
    {reserved}
    {select}
    bind:sorting
    bind:this={cards}
    {received}
    help={() => options.open()}
  />
  <div class="actions">
    {#if allowFactors}
      {#if factors}
        <button onclick={removeFormula}>式を外す</button>
        <button onclick={() => op('*')} disabled={!canSeparate(tokens, '*')}>×</button>
        <button onclick={() => op('^')} disabled={!canSeparate(tokens, '^')}>指数</button>
      {:else}
        <button onclick={() => op('=')} disabled={!canSeparate(tokens, '=')}>分解する</button>
      {/if}
    {/if}
    <div class="controls">
      {#if drawEnabled}<button onclick={() => act('draw')} disabled={disabled || !canDraw}>
          {view.noDraw
            ? 'ドロー不可'
            : view.drew && mine
              ? 'ドロー済み'
              : exercise?.drawLabel || '引く'}
        </button>{/if}
      {#if canPass}<button onclick={() => act('pass')} {disabled}>パス</button>{/if}
      <button class="primary" onclick={() => act('play')} disabled={disabled || !playable}>
        出す
      </button>
    </div>
  </div>
  {#if saved.length}
    <div class="row" role="group" aria-label="控えた手">
      <small class="muted num">
        控え {saved.length}/3　控え以外{hand.length - reserved.size}枚{overlap
          ? '　重複' + overlap + '枚'
          : ''}
      </small>
      {#each saved as item, i}
        <div class="saved">
          <button
            class="num scroll"
            onclick={() => restore(item)}
            title="選択を戻す"
            aria-label={'控え' + (i + 1) + 'を選択 ' + item.text}
          >
            <small class="muted">控{i + 1}</small>　<Expression text={item.text} />
          </button>
          <button
            class="icon"
            onclick={() => {
              remember()
              saved = saved.filter((s) => s !== item)
            }}
            title="控えを削除"
            aria-label={'控え' + (i + 1) + 'を削除'}
          >
            <X size={16} />
          </button>
        </div>
      {/each}
    </div>
  {/if}
  {#if localHints && room.practice && mine}
    <section class="panel stack">
      <div class="spread">
        <h3>練習のヒント</h3>
        {#if advisedAt !== view.log.length}
          <button onclick={hints} disabled={advising || disabled}>候補を見る</button>
        {:else}
          <button onclick={() => (advisedAt = -1)}>閉じる</button>
        {/if}
      </div>
      {#if advisedAt === view.log.length}
        {#if advice.length}
          <small class="muted">押すと手札から選択します。</small>
        {/if}
        {#each advice as candidate}
          <div class="row">
            <button onclick={() => choose(candidate.action)} class="num scroll">
              {candidate.text}
            </button><small>{candidate.reason}</small>
          </div>
        {:else}
          <p>この局面では候補が見つかりませんでした。</p>
        {/each}
      {/if}
    </section>
  {/if}
</section>

{#if editing}
  <SelectionEditor
    {startOnJoker}
    initial={{ tokens, declared }}
    {room}
    order={preferred}
    {accept}
    dismiss={() => (editing = false)}
  />
{/if}

<HandNotationDialog
  bind:this={notation}
  {room}
  {hand}
  {indices}
  {preferred}
  {allowFactors}
  {symbolsOnly}
  base={settings.base}
  {handVersion}
  {accept}
/>
<HandHelpDialog
  bind:this={options}
  {settings}
  {symbolsOnly}
  {allowFactors}
  {drawEnabled}
  {planKey}
  {jokerKey}
/>

<style>
  .composer {
    position: relative;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 8px;
  }
  .preview {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    min-width: 0;
    padding: 4px 12px;
    min-height: max(68px, calc(var(--xl) * 1.4 + var(--sm) * 1.7 + 8px));
    background: var(--surface);
    border-radius: var(--radius);
  }
  .tools {
    margin-left: auto;
    gap: 4px;
  }
  .expression {
    flex: 1 1 200px;
    min-width: 0;
    min-height: calc(var(--xl) * 1.4);
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    align-content: center;
  }
  .calculation {
    display: flex;
    gap: 12px;
    align-items: baseline;
  }
  .calculation small {
    flex: none;
  }
  .expression .scroll {
    font-size: var(--xl);
    line-height: 1.4;
    font-weight: 700;
  }
  .expression small {
    display: block;
    overflow: auto;
  }
  .saved {
    display: flex;
    max-width: 100%;
  }
  .saved .num {
    display: block;
    padding-inline: 12px;
    border-radius: var(--radius) 0 0 var(--radius);
  }
  .saved .icon {
    flex-shrink: 0;
    border-left: 0;
    border-radius: 0 var(--radius) var(--radius) 0;
  }
  .actions,
  .controls {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .actions {
    flex-wrap: wrap;
  }
  .controls {
    margin-left: auto;
  }
  .controls button {
    min-width: 80px;
  }
  .controls button.primary {
    min-width: 128px;
  }
  @media (max-width: 767px) {
    .controls {
      flex: 1 1 212px;
    }
    .controls button {
      padding-inline: 8px;
    }
    .actions button {
      font-size: var(--sm);
    }
    .controls button {
      min-width: 0;
      flex: 1;
    }
    .controls button:first-child,
    .controls button.primary {
      min-width: 0;
      flex: 1.5;
    }
    .preview {
      padding: 4px 8px;
    }
    .preview button.icon {
      width: 36px;
      min-height: 36px;
    }
    .preview button.edit {
      min-height: 36px;
      padding: 4px;
      font-size: var(--sm);
    }
    .tools {
      width: 100%;
      flex-wrap: nowrap;
      justify-content: flex-end;
    }
    .tools button.edit {
      margin-right: auto;
      min-width: 0;
      letter-spacing: 0;
    }
  }
</style>
