<script lang="ts">
  import { features } from '../features'
  import { BookmarkPlus, CornerUpLeft, CornerUpRight, Keyboard, X } from 'lucide-svelte'
  import { onMount, tick } from 'svelte'
  import { handleJokerKey, jokerTarget, rankKey } from './keys'
  import HandCards from './HandCards.svelte'
  import { call, online, prefs, sound, toast } from '../app'
  import { hasRule, isClassic, type Action, type Candidate, type View } from '../rules/types'
  import { cardsOnly } from './mode'
  import { arrivals } from './arrivals'
  import type { Exercise } from './local'
  import type { Active, Send } from './api'
  import {
    beatsField,
    compose,
    readPlay,
    writePlay,
    writeDeclarations,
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
  import NotationCards from './NotationCards.svelte'
  import TableLine from './TableLine.svelte'
  import type { Selection } from './sequence'
  import { reservations, afterPlay, type Plan, type Submission } from './plans'

  export let initialAction: Action | undefined = undefined
  export let exercise: Exercise | undefined = undefined
  export let room: Active
  export let busy: boolean
  export let syncing = false
  export let now = 0
  export let send: Send
  export let localHints: (() => Promise<Candidate[]>) | undefined = undefined

  let tokens: Token[] = []
  let declared: Declared = {}
  let declaring: number | undefined
  let saved: Plan[] = []
  type Edit = Selection & { saved: Plan[] }
  let back: Edit[] = []
  let forward: Edit[] = []
  let pending: Submission | undefined
  $: reserved = reservations(saved)
  $: overlap = [...reserved.values()].filter((slots) => slots.length > 1).length
  let sortedHand: number[] = []
  let sorting = false
  let lastHand: string[] = []
  let lastIndex = -1
  let handVersion = 0
  let advising = false
  let advice: Candidate[] = []
  let advisedAt = -1
  let options: HTMLDialogElement
  let editing = false
  let startOnJoker = false
  let pinned = false
  function openEditor(jokers = false) {
    startOnJoker = jokers
    editing = true
  }
  function trackTable(marker: HTMLElement) {
    const observer = new IntersectionObserver(([entry]) => {
      pinned = !entry.isIntersecting && entry.boundingClientRect.top < 0
    })
    observer.observe(marker)
    return { destroy: () => observer.disconnect() }
  }
  let typing = false
  let summary: HTMLDivElement
  let notation: HTMLDialogElement
  let manualInput: HTMLInputElement
  let written = ''
  let mistake = ''
  let numberInput = $prefs.notation === 'numbers'
  let keyboardNavigation = false
  async function revealEnd(_text: string) {
    await tick()
    if (summary) summary.scrollTo({ left: summary.scrollWidth })
  }
  function accept(selection: Selection) {
    if (syncing) return
    remember()
    tokens = selection.tokens
    declared = selection.declared
    sorting = false
  }
  async function openNotation() {
    const version = handVersion
    mistake = ''
    written = writePlay(tokens, hand, declared, symbolsOnly, false, numberInput)
    await tick()
    if (!notation || syncing || version !== handVersion) return
    notation.showModal()
    typing = true
    manualInput.focus()
    manualInput.select()
  }
  function inspectText(
    text: string,
    cards: string[],
    available: number[],
    allow: boolean,
    symbols: boolean,
    numbers: boolean,
  ) {
    try {
      return { selection: readPlay(text, cards, available, allow, symbols, numbers), error: '' }
    } catch (e) {
      return { selection: undefined, error: (e as Error).message }
    }
  }
  function useNumbers(numbers: boolean) {
    const selected = parsed?.selection
    numberInput = numbers
    mistake = ''
    if (selected) {
      const suited = /[shdc♠♥♦♣]/i.test(written)
      written = writePlay(selected.tokens, hand, selected.declared, symbolsOnly, suited, numbers)
    }
  }
  function insertNotation(fragment: string) {
    const start = manualInput.selectionStart ?? written.length
    const end = manualInput.selectionEnd ?? start
    if (written.length - (end - start) + fragment.length > manualInput.maxLength) return
    manualInput.setRangeText(fragment, start, end, 'end')
    written = manualInput.value
    mistake = ''
    manualInput.focus()
  }
  function declare(next: Declared) {
    remember()
    declared = next
  }
  function declareInText(next: Declared) {
    const current = parsed?.selection
    if (!current || syncing) return
    // Changing only the declarations keeps explicit suit marks, spaces and
    // superscript notation in the typed expression intact.
    const body = written
      .split(/[|｜]/, 1)[0]
      .trimEnd()
      .replace(/[#＃]$/, '')
    written = body + writeDeclarations(current.tokens, hand, next)
    mistake = ''
  }
  function parseNotation() {
    if (syncing || !parsed) return
    if (!parsed.selection) {
      mistake = parsed.error
      return
    }
    accept(parsed.selection)
    notation.close()
  }
  $: view = room.view
  $: seat = room.me!
  $: mine = seat === view.turn && !room.paused
  $: giveTo = view.giveTo == null ? undefined : room.players[view.giveTo]
  $: hand = view.hands[seat]
  $: received = arrivals(view.log, room.practiceFrom || 0, seat, hand.length)
  $: settings = room.config.settings
  $: classic = isClassic(settings)
  $: symbolsOnly = cardsOnly(settings)
  $: allowFactors = !symbolsOnly && hasRule(settings, 'factors')
  $: drawEnabled = (exercise?.draw ?? true) && hasRule(settings, 'draw')
  $: canPass = exercise?.pass ?? true
  $: canDraw = drawEnabled && !view.noDraw && !view.drew && view.remaining > 0
  $: checkHand(view, seat)
  $: made = draft(tokens, hand, declared, settings.base, symbolsOnly)
  $: soloValue = !symbolsOnly && made.text === 'X' ? declared[indices[0]] : undefined
  $: preview = soloValue == null ? made.text : soloValue.toString(settings.base).toUpperCase()
  $: if (summary && preview) void revealEnd(preview)
  $: factors = tokens.includes('=')
  $: indices = tokens.filter(numeric)
  $: preferred = reserved.size
    ? [...sortedHand.filter((i) => !reserved.has(i)), ...sortedHand.filter((i) => reserved.has(i))]
    : sortedHand
  $: available = typing ? [...indices, ...preferred.filter((i) => !indices.includes(i))] : []
  $: parsed = typing
    ? inspectText(written, hand, available, allowFactors, symbolsOnly, numberInput)
    : undefined
  $: chosenPlan = saved.findIndex(
    (s) =>
      s.tokens.length === tokens.length &&
      s.tokens.every((t, i) => t === tokens[i] && (!numeric(t) || declared[t] === s.declared[t])),
  )
  $: alreadySaved = chosenPlan >= 0
  $: assigned = [$prefs.playKey, $prefs.passKey, $prefs.drawKey].map((key) => key.toLowerCase())
  $: planKey = $prefs.keys && !assigned.includes('b')
  $: jokerKey = $prefs.keys && !assigned.includes('v')
  $: required = hasRule(settings, 'sameCount') ? view.field?.cards.length : undefined
  $: mismatched = !!required && required !== made.count
  $: unbeatableJoker = view.field?.value === 'X' && !hasRule(settings, 'jokerCut')
  $: weak =
    !!view.field &&
    !symbolsOnly &&
    hasRule(settings, 'numberOrder') &&
    made.complete &&
    !mismatched &&
    (unbeatableJoker ||
      !beatsField(made.text === 'X' ? 'X' : made.decimal, view.field.value, view.revolution))
  $: playable = made.complete && (exercise?.feedback || (!mismatched && !weak))
  $: disabled = !mine || busy || syncing || (!exercise?.offline && !localHints && !$online)

  async function hints() {
    if (disabled || advising || !room.practice) return
    advising = true
    const index = view.log.length
    const version = handVersion
    try {
      const next = await (localHints
        ? localHints()
        : call<Candidate[]>('play.hint', { id: room.id, index }))
      if (syncing || version !== handVersion || index !== view.log.length) return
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
            .filter(
              (move) =>
                move.seat === owner && ['play', 'give', 'discard'].includes(move.action.type),
            )
    if (spent.length || index < lastIndex || !lastHand.every((c, i) => next[i] === c)) {
      saved =
        !syncing &&
        pending?.index === lastIndex &&
        spent.length === 1 &&
        spent[0] === state.log[lastIndex]
          ? afterPlay(saved, lastHand, next, spent[0], pending)
          : []
      handVersion++
      resetEdits()
      sorting = false
      advisedAt = -1
      advice = []
      written = ''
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
    if (!edit || syncing) return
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
  async function transfer(type: 'give' | 'discard') {
    if (disabled || tokens.length !== 1 || indices.length !== 1) return
    if (type === 'give' ? !giveTo : !view.canDiscard) return
    const card = hand[indices[0]]
    const question = type === 'give' ? giveTo?.name + 'に渡しますか？' : '捨てますか？'
    if ($prefs.confirmPlay && !confirm(card[0] + 'を' + question)) return
    const action: Action = { type, cards: [card] }
    await submit(action)
  }
  async function submit(action: Action) {
    const sent = { index: view.log.length, action, indices: [...indices] }
    if (saved.length && !exercise && ['play', 'give', 'discard'].includes(action.type))
      pending = sent
    const ok = await send('action', { index: sent.index, action })
    if (!ok && pending === sent) pending = undefined
    return ok
  }
  function keydown(e: KeyboardEvent) {
    if (e.key === 'Tab' || e.key.startsWith('Arrow') || e.key === 'Home' || e.key === 'End')
      keyboardNavigation = true
    if (
      syncing ||
      !$prefs.keys ||
      e.defaultPrevented ||
      e.isComposing ||
      e.repeat ||
      document.querySelector('dialog[open]:not([data-trial])')
    )
      return
    const node = e.target as HTMLElement
    if (node?.closest('input,select,textarea,[contenteditable="true"],summary')) return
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
    if (
      (key === 'enter' || key === ' ') &&
      node?.closest('button,a') &&
      (keyboardNavigation || key === ' ' || !node?.closest('.card-btn'))
    )
      return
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
</script>

<svelte:window
  on:keydown={keydown}
  on:blur={() => (declaring = undefined)}
  on:pointerdown={() => {
    declaring = undefined
    keyboardNavigation = false
  }}
/>

<section
  class="composer"
  class:track={!exercise && !localHints}
  aria-label="手札と操作"
  inert={syncing}
>
  {#if !exercise && !localHints}
    <span class="marker" aria-hidden="true" use:trackTable></span>
  {/if}
  <div class="bar">
    {#if pinned}
      <div class="context" aria-hidden="true"><TableLine {room} {now} {syncing} brief /></div>
    {/if}
    <div class="preview">
      <div class="expression" aria-live="polite">
        {#if tokens.length}
          <div class="calculation">
            <div class="scroll num" bind:this={summary}><Expression text={preview} /></div>
            <small class="muted num">
              {made.count}枚{factors
                ? ' ＋ 式 ' + (indices.length - made.count) + '枚'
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
        {:else}
          <small class="muted">
            {#if $prefs.smartHints && mine && required && required > hand.length}
              場は{required}枚です。{canDraw
                ? '1枚引くかパスできます。'
                : '枚数が足りません。パスしてください。'}
            {:else}
              出す順に手札を選んでください。
            {/if}
          </small>
        {/if}
      </div>
      <div class="row tools">
        <button class="edit" on:click={() => openEditor()}>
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
          on:click={keep}
        >
          <BookmarkPlus size={20} />
        </button>
        <button class="icon" aria-label="数譜入力" title="数譜入力" on:click={openNotation}>
          <Keyboard size={20} />
        </button>
        <button
          class="icon"
          disabled={!back.length}
          aria-label="1つ戻す"
          title="選択を1つ戻す"
          on:click={() => restoreEdit()}
        >
          <CornerUpLeft size={20} />
        </button>
        <button
          class="icon"
          disabled={!forward.length}
          aria-label="選択をやり直す"
          title="選択をやり直す"
          on:click={() => restoreEdit(true)}
        >
          <CornerUpRight size={20} />
        </button>
        <button
          class="icon"
          disabled={!tokens.length}
          aria-label="選択を解除"
          title="選択を解除"
          on:click={cancelSelection}
        >
          <X size={20} />
        </button>
      </div>
    </div>
  </div>
  {#if made.needs.length || soloValue != null}
    <JokerValues {hand} {tokens} {declared} change={declare}>
      {#if made.needs.length > 1}
        <button class="link" on:click={() => openEditor(true)}>Xをまとめて宣言</button>
      {/if}
    </JokerValues>
  {/if}
  <HandCards
    {hand}
    {handVersion}
    {syncing}
    {classic}
    {indices}
    {reserved}
    {select}
    bind:sorting
    bind:sortedHand
    {received}
    help={() => options.showModal()}
  />
  <div class="actions">
    {#if allowFactors}
      {#if factors}
        <button on:click={removeFormula}>式を外す</button>
        <button on:click={() => op('*')} disabled={!canSeparate(tokens, '*')}>×</button>
        <button on:click={() => op('^')} disabled={!canSeparate(tokens, '^')}>指数</button>
      {:else}
        <button on:click={() => op('=')} disabled={!canSeparate(tokens, '=')}>分解する</button>
      {/if}
    {/if}
    <div class="controls">
      {#if drawEnabled}<button on:click={() => act('draw')} disabled={disabled || !canDraw}>
          {view.noDraw
            ? 'ドロー不可'
            : view.drew && mine
              ? 'ドロー済み'
              : exercise?.drawLabel || '引く'}
        </button>{/if}
      {#if canPass}<button on:click={() => act('pass')} {disabled}>パス</button>{/if}
      <button class="primary" on:click={() => act('play')} disabled={disabled || !playable}>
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
            on:click={() => restore(item)}
            title="選択を戻す"
            aria-label={'控え' + (i + 1) + 'を選択 ' + item.text}
          >
            <small class="muted">控{i + 1}</small>　<Expression text={item.text} />
          </button>
          <button
            class="icon"
            on:click={() => {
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
  {#if mine && (giveTo || view.canDiscard)}
    <div class="row">
      {#if giveTo}
        <button disabled={disabled || tokens.length !== 1} on:click={() => transfer('give')}>
          {giveTo.name}に渡す
        </button>
      {/if}
      {#if view.canDiscard}
        <button disabled={disabled || tokens.length !== 1} on:click={() => transfer('discard')}>
          捨てる
        </button>
      {/if}
      <small class="muted">1枚だけ表向きにします。続けて自分の手番です。</small>
    </div>
  {/if}
  {#if room.practice && mine}
    <section class="panel stack">
      <div class="spread">
        <h3>練習のヒント</h3>
        {#if advisedAt !== view.log.length}
          <button on:click={hints} disabled={advising || disabled}>候補を見る</button>
        {:else}
          <button on:click={() => (advisedAt = -1)}>閉じる</button>
        {/if}
      </div>
      {#if advisedAt === view.log.length}
        <small class="muted">候補を押すと手札からその組み合わせを選択します。</small>
        {#each advice as candidate}
          <div class="row">
            <button on:click={() => choose(candidate.action)} class="num scroll">
              {candidate.text}
            </button><small>{candidate.reason}</small>
          </div>
        {:else}
          <p>
            この局面では候補が見つかりませんでした。{canDraw
              ? '1枚引くか、パスしてください。'
              : 'パスして次の機会を待ちましょう。'}
          </p>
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
    {now}
    {syncing}
    order={preferred}
    {accept}
    dismiss={() => (editing = false)}
  />
{/if}

<dialog closedby="any" bind:this={notation} aria-label="数譜入力" on:close={() => (typing = false)}>
  <form class="stack" on:submit|preventDefault={parseNotation}>
    <div class="spread">
      <h2>数譜入力</h2>
      <div class="row">
        <label class="check">
          <input
            type="checkbox"
            checked={numberInput}
            on:change={(e) => useNumbers(e.currentTarget.checked)}
          />数字で入力
        </label>
        <button type="button" class="icon" aria-label="閉じる" on:click={() => notation.close()}>
          <X size={20} />
        </button>
      </div>
    </div>
    {#if typing}<TableLine {room} {now} {syncing} />{/if}
    <label class="field">
      札の並び
      <input
        bind:this={manualInput}
        bind:value={written}
        on:input={() => (mistake = '')}
        required
        maxlength="1024"
        placeholder={numberInput ? '12 13' : 'QK'}
        inputmode={numberInput ? 'numeric' : 'text'}
        autocomplete="off"
        autocapitalize="characters"
        spellcheck="false"
      />
    </label>
    {#if numberInput || allowFactors || (!symbolsOnly && hand.includes('X'))}
      <div class="symbols" role="group" aria-label="数譜の記号">
        {#if numberInput}
          <button type="button" on:click={() => insertNotation(' ')}>区切り</button>
        {/if}
        {#if allowFactors}
          <button type="button" aria-label="等号を挿入" on:click={() => insertNotation('=')}>
            =
          </button>
          <button type="button" aria-label="掛け算を挿入" on:click={() => insertNotation('*')}>
            ×
          </button>
          <button type="button" aria-label="指数記号を挿入" on:click={() => insertNotation('^')}>
            ^
          </button>
        {/if}
        {#if hand.includes('X')}
          {#if numberInput}
            <button type="button" aria-label="Xを挿入" on:click={() => insertNotation('X')}>
              X
            </button>
          {/if}
          {#if !symbolsOnly}
            <button type="button" aria-label="Xの宣言を挿入" on:click={() => insertNotation('|X=')}>
              |X=
            </button>
          {/if}
        {/if}
      </div>
    {/if}
    {#if parsed?.selection}
      {#key written}
        <NotationCards
          selection={parsed.selection}
          {hand}
          order={available}
          {symbolsOnly}
          numbers={numberInput}
          base={settings.base}
          replace={(text) => (written = text)}
        />
      {/key}
      {#if !symbolsOnly && parsed.selection.tokens.length > 1}
        <JokerValues
          {hand}
          tokens={parsed.selection.tokens}
          declared={parsed.selection.declared}
          change={declareInText}
        />
      {/if}
    {/if}
    {#if mistake}<p class="error" role="alert">{mistake}</p>{/if}
    <button class="primary" disabled={syncing}>札を選択</button>
    <small>
      手札の選択だけを変更します。{#if room.timer?.deadline}入力中も時計は進みます。{/if}
    </small>
    <small class="muted">
      {#if numberInput}
        1〜13とXを空白かカンマで区切ります。<span class="num">12 13</span> はQとKの2枚です。
      {:else}
        A、2〜9、T、J、Q、K、Xを続けて入力します。1はA、0はTです。
      {/if}
      {#if allowFactors}合成数出しは <span class="num"> 6=2*3 </span>
        や <span class="num">8=2^3</span>（8=2³）と入力します。{/if}
      {#if !symbolsOnly && hand.includes('X')}Xの値はプレビューで選ぶか、 <span class="num">
          {numberInput ? 'X 3|X=2' : 'X3|X=2'}
        </span>
        のように追加できます。未定なら
        <span class="num">|X=?</span> と書けます。{/if}
    </small>
    <details>
      <summary>スートを指定する</summary>
      <small>
        <b class="num">{numberInput ? '12♠ 13♦' : 'Q♠K♦'}</b> や
        <b class="num">{numberInput ? '12s 13d' : 'QsKd'}</b>
        のように、各札の後に付けます。指定のない札は手札から自動で選びます。<br />
        <b class="num">s ♠　h ♥　d ♦　c ♣</b>
      </small>
      {#if parsed?.selection}
        {@const selected = parsed.selection}
        <div class="row">
          <button
            type="button"
            class="link"
            on:click={() =>
              (written = writePlay(
                selected.tokens,
                hand,
                selected.declared,
                symbolsOnly,
                true,
                numberInput,
              ))}
          >
            スートを補う
          </button>
          <button
            type="button"
            class="link"
            on:click={() =>
              (written = writePlay(
                selected.tokens,
                hand,
                selected.declared,
                symbolsOnly,
                false,
                numberInput,
              ))}
          >
            スートを省く
          </button>
        </div>
      {/if}
    </details>
  </form>
</dialog>
<dialog closedby="any" bind:this={options} aria-label="手札の操作">
  <div class="stack">
    <div class="spread">
      <h2>手札の操作</h2>
      <button class="icon" aria-label="閉じる" on:click={() => options.close()}>
        <X size={20} />
      </button>
    </div>
    <p>札を押すと選択、もう一度押すと解除します。相手が考えている間も出す札を用意できます。</p>
    <p>
      新しく手札に入った札には、引（ドロー）、受（受け取り）、追（追加ドロー）、罰（誤宣言）の印が付きます。「並べ替え」で新しい札を前にまとめられます。
    </p>
    <p>
      「{allowFactors
        ? '札と式を編集'
        : '選んだ札を編集'}」では、選んだ札を動かしたり、途中に別の札を入れたりできます。「選択に反映」を押すまで元の選択は変わりません。
    </p>
    {#if !symbolsOnly}
      <details>
        <summary>数の作り方</summary>
        <div class="stack notes">
          <p>
            Aは1、Tは10、Jは11、Qは12、Kは13です。{#if settings.base === 10}Q、Kの順なら
              <b class="num">
                1213
              </b>。4桁ですが、場には2枚として出します。{:else}各札を{settings.base}進数で表して、その順につなぎます。{/if}
          </p>
          <p>
            {#if hasRule(settings, 'jokerCut')}Xを1枚で出すと、相手の手番を挟まずに場が流れます。同じ人が3回連続で出すと失格です。{/if}Xをほかの札と使うときは0〜13を宣言します。数の先頭に0は使えません。
          </p>
          {#if allowFactors && settings.base === 10}
            <p>
              6を選んで「分解する」を押し、2、×、3と選ぶと
              <b class="num">6 = 2 × 3</b>。場に残るのは6の1枚で、手札からは3枚減ります。
            </p>
          {/if}
          {#if features.learn}<a href="#/learn/tutorial" target="_blank" rel="noopener">
              標準ルールの遊び方を試す
            </a>{/if}
        </div>
      </details>
    {/if}
    <p>
      <BookmarkPlus
        size={16}
        aria-hidden="true"
      />「手を控える」で、考え中の手を3つまで残せます。控えを押すと札と宣言が戻ります。
      {#if !exercise}使わなかった札だけの控えは次の手番にも残ります。誤宣言、別タブから札を出した場合、ページ移動で消えます。{/if}
      手札の「控」は控えの番号です。キーや数譜で同じ数字を選ぶと、控えていない札を優先します。「並べ替え」で控えた札を後ろにまとめられます。
    </p>
    <p>選んだ札は「数譜入力」で編集できます。入力後に手札で確認し、「出す」を押してください。</p>
    {#if allowFactors}
      <p>
        合成数出しは、数を作って「分解する」を押し、残りの札で式を作ります。「×」で次の素因数、「指数」で累乗を入力します。「指数」をもう一度押すと指数を重ねられます。
      </p>
      <p>
        札を先に並べた場合は「札と式を編集」で札を選び、その後の記号を決めます。「つなぐ」で記号を外せます。別の位置で「＝」を押すと等号を移動します。
      </p>
      <p>
        式の右辺を選ぶと、因数を指数ごと外したり順番を入れ替えたりできます。{#if $prefs.keys}Alt＋Shift＋左右キーでも入れ替えられます。{/if}
      </p>
    {/if}
    <p>
      手札の順序を変えるには、「並べ替え」を押し、移動する札、移動先の札の順に選んでください。{#if $prefs.dragSort}タッチ操作では「並べ替え」中にドラッグでも移せます。{/if}
    </p>
    <p>
      2枚以上を選んでから「並べ替え」を押すと、その順にまとめることもできます。選んだ札はそのままです。
    </p>
    <p>矢印キーで札の間を移動できます。Homeで先頭、Endで末尾です。</p>
    {#if $prefs.keys}
      <dl>
        <dt>札</dt>
        <dd>A〜K、1〜9、0またはT、X</dd>
        <dt>出す</dt>
        <dd>{$prefs.playKey}</dd>
        <dt>パス</dt>
        <dd>{$prefs.passKey}</dd>
        {#if drawEnabled}<dt>引く</dt>
          <dd>{$prefs.drawKey}</dd>{/if}
        <dt>解除</dt>
        <dd>Backspaceで末尾、Escで全解除</dd>
        <dt>選択を戻す</dt>
        <dd>Ctrl＋Z、Shiftも押すとやり直し。Macでは⌘を使えます。</dd>
        {#if planKey}<dt>控え</dt>
          <dd>Bで控える、Shift＋Bで順に戻す</dd>{/if}
        {#if jokerKey && !symbolsOnly}<dt>Xの宣言</dt>
          <dd>Vで宣言を開始し、0〜9・A・T・J・Q・Kで指定</dd>{/if}
        <dt>並べ替え</dt>
        <dd>Alt＋矢印キー、Alt＋Home、Alt＋End</dd>
      </dl>
    {/if}
    <a href="#/settings" target="_blank" rel="noopener">環境設定でキーや確認方法を変更</a>
  </div>
</dialog>

<style>
  form.stack {
    gap: 12px;
  }
  .symbols {
    display: flex;
    gap: 4px;
    flex-wrap: wrap;
  }
  .symbols button {
    font-size: var(--sm);
    padding: 4px 8px;
    min-width: 40px;
  }
  .composer {
    position: relative;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 8px;
  }
  .marker {
    position: absolute;
    top: -32px;
    width: 1px;
    height: 1px;
    pointer-events: none;
  }
  .context {
    display: none;
  }
  @media (min-height: 560px) {
    .track .bar {
      position: sticky;
      top: 32px;
      z-index: 2;
    }
    .track .context {
      display: grid;
      align-items: center;
      grid-template-columns: minmax(0, 1fr);
      position: absolute;
      inset: auto 0 100%;
      height: 32px;
      background: var(--bg);
    }
    .track :global(.card-btn),
    .track :global(select),
    .track button {
      scroll-margin-top: 148px;
    }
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
  .notes {
    margin-top: 8px;
    gap: 8px;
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
  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 8px 16px;
    font-size: var(--sm);
  }
  dt {
    font-weight: 700;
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
