<script lang="ts">
  import { CornerUpLeft, CircleHelp, Keyboard, X } from 'lucide-svelte'
  import { onMount } from 'svelte'
  import Card from '../Card.svelte'
  import { call, online, prefs, sound, toast } from '../app'
  import type { Action, Candidate } from '../rules/types'
  import type { Active, Send } from './api'
  import {
    compose,
    readPlay,
    remapOrder,
    canSeparate,
    draft,
    numeric,
    sorted,
    without,
    type Declared,
    type Token,
  } from './draft'
  import Expression from './Expression.svelte'

  export let room: Active
  export let busy: boolean
  export let send: Send
  export let localHints: (() => Promise<Candidate[]>) | undefined = undefined

  let tokens: Token[] = []
  let declared: Declared = {}
  let order: number[] = []
  let sort = $prefs.sort
  let dragging: number | undefined
  let sorting = false
  let width = 640
  let lastHand: string[] = []
  let autoAt = -1
  let advising = false
  let advice: Candidate[] = []
  let advisedAt = -1
  let options: HTMLDialogElement
  let notation: HTMLDialogElement
  let manualInput: HTMLInputElement
  let written = ''
  let mistake = ''
  let keyboardNavigation = false
  function openNotation() {
    mistake = ''
    written = ''
    notation.showModal()
    manualInput.focus()
  }
  function parseNotation() {
    try {
      const selection = readPlay(written, hand, sortedHand, settings.factors, classic)
      tokens = selection.tokens
      declared = selection.declared
      sorting = false
      notation.close()
    } catch (e) {
      mistake = (e as Error).message
    }
  }
  let buttons: HTMLButtonElement[] = []
  $: view = room.view
  $: seat = room.me!
  $: mine = seat === view.turn && !room.paused
  $: giveTo = view.giveTo == null ? undefined : room.players[view.giveTo]
  $: hand = view.hands[seat]
  $: settings = room.config.settings
  $: classic = settings.preset === 'classic'
  $: canDraw = !classic && !view.noDraw && !view.drew && view.remaining > 0
  $: sortedHand = sorted(hand, sort, order, classic)
  $: cardSize = Math.round(
    (Math.max(44, Math.min(60, (width + 8) / Math.min(11, hand.length) - 8)) * $prefs.cardSize) /
      100,
  )
  $: checkHand(hand)
  $: made = draft(tokens, hand, declared, settings.base, classic)
  $: factors = tokens.includes('=')
  $: indices = tokens.filter(numeric)
  $: required = view.field?.cards.length
  $: mismatched = !!required && required !== made.count && !settings.modules.length
  $: playable = made.complete && !mismatched
  $: disabled = !mine || busy || (!localHints && !$online)
  $: auto =
    $prefs.autoPass &&
    !$prefs.confirmPass &&
    !disabled &&
    !canDraw &&
    !!required &&
    required > hand.length &&
    !settings.modules.length
  $: if (auto && autoAt !== view.log.length) void autoPass(view.log.length)

  async function hints() {
    if (disabled || advising || !room.practice) return
    advising = true
    const index = view.log.length
    try {
      advice = await (localHints
        ? localHints()
        : call<Candidate[]>('play.hint', { id: room.id, index }))
      advisedAt = index
    } catch (e) {
      toast((e as Error).message, true)
    } finally {
      advising = false
    }
  }
  function choose(action: Action) {
    try {
      const selection = compose(hand, action)
      tokens = selection.tokens
      declared = selection.declared
    } catch (e) {
      toast((e as Error).message, true)
    }
  }
  function checkHand(next: string[]) {
    if (!lastHand.every((c, i) => next[i] === c)) {
      clear()
      if (order.length) order = remapOrder(lastHand, order, next)
      sorting = false
    }
    lastHand = next
  }
  function select(i: number) {
    if (sorting) {
      if (dragging === undefined) dragging = i
      else place(i)
      return
    }
    if (tokens.includes(i)) {
      tokens = without(tokens, i)
      delete declared[i]
    } else tokens = [...tokens, i]
    sound('tap')
  }
  function op(sym: '=' | '*' | '^') {
    if (canSeparate(tokens, sym)) tokens = [...tokens, sym]
  }
  function clear() {
    tokens = []
    declared = {}
  }
  function undo() {
    const last = tokens[tokens.length - 1]
    if (numeric(last)) delete declared[last]
    tokens = tokens.slice(0, -1)
  }
  function place(target: number) {
    if (dragging === undefined) return
    if (dragging !== target) {
      order = [...sortedHand]
      const index = order.indexOf(target)
      order.splice(order.indexOf(dragging), 1)
      order.splice(index, 0, dragging)
      sort = 'manual'
    }
    dragging = undefined
  }
  function autoPass(index: number) {
    autoAt = index
    void act('pass')
  }
  async function act(type: 'play' | 'draw' | 'pass') {
    if (disabled || (type === 'play' && !playable) || (type === 'draw' && !canDraw)) return
    if (
      type === 'play' &&
      $prefs.confirmPlay &&
      !confirm(made.text.replaceAll('*', ' × ') + ' を出しますか？')
    )
      return
    if (type === 'pass' && $prefs.confirmPass && !confirm('この手番をパスしますか？')) return
    const action: Action = type === 'play' ? made.action : { type }
    if ((await send('action', { index: view.log.length, action })) && type === 'play') clear()
  }
  async function transfer(type: 'give' | 'discard') {
    if (disabled || tokens.length !== 1 || indices.length !== 1) return
    if (type === 'give' ? !giveTo : !view.canDiscard) return
    const card = hand[indices[0]]
    const question = type === 'give' ? giveTo?.name + 'に渡しますか？' : '捨てますか？'
    if ($prefs.confirmPlay && !confirm(card[0] + 'を' + question)) return
    const action: Action = { type, cards: [card] }
    if (await send('action', { index: view.log.length, action })) clear()
  }
  function keydown(e: KeyboardEvent) {
    if (
      !$prefs.keys ||
      e.defaultPrevented ||
      e.isComposing ||
      e.ctrlKey ||
      e.metaKey ||
      e.repeat ||
      document.querySelector('dialog[open]')
    )
      return
    if (e.key === 'Tab') keyboardNavigation = true
    const node = e.target as HTMLElement
    if (node?.closest('input,select,textarea,[contenteditable="true"],summary')) return
    const key = e.key.toLowerCase()
    if (e.altKey) {
      if (dragging === undefined && ['arrowleft', 'arrowright'].includes(key)) {
        const i = buttons.indexOf(node as HTMLButtonElement)
        const j = sortedHand.indexOf(i) + (key === 'arrowleft' ? -1 : 1)
        if (i >= 0 && sortedHand[j] !== undefined) {
          e.preventDefault()
          dragging = i
          place(sortedHand[j])
          requestAnimationFrame(() => buttons[i]?.focus())
        }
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
    else if (key === 'escape') clear()
    else if (key === 'backspace') undo()
    else if (settings.factors && (key === '=' || key === '*' || key === '^')) op(key)
    else if (/^[0-9atjqkx]$/.test(key)) {
      const rank = key === '1' ? 'A' : key === '0' ? 'T' : key.toUpperCase()
      const next = sortedHand.find((i) => hand[i][0] === rank && !indices.includes(i))
      if (next !== undefined) select(next)
      else toast('その札は残っていません。手札を確認してください。', true)
    } else return
    e.preventDefault()
  }
  onMount(() => {
    if (sort === 'manual') order = hand.map((_, i) => i)
  })
</script>

<svelte:window on:keydown={keydown} on:pointerdown={() => (keyboardNavigation = false)} />

<section class="composer" aria-label="手札と操作">
  <div class="preview">
    <div class="expression" aria-live="polite">
      {#if tokens.length}
        <div class="scroll num"><Expression text={made.text} /></div>
        <small class="muted">
          {made.count}枚{factors ? ' ＋ 式 ' + (indices.length - made.count) + '枚' : ''}
          {#if $prefs.decimal && settings.base !== 10 && made.complete && !classic && made.text !== 'X'}
            <span class="num">（10進数 {made.decimal}）</span>
          {/if}
          {#if made.leadingZero}<span class="error">先頭の0を変更してください。</span>
          {:else if $prefs.smartHints && mismatched}　場には{required}枚で出します。
          {:else if factors && !made.complete}　因数と指数を札で指定してください。{/if}
        </small>
      {:else}
        <small class="muted">
          {sorting ? '移動する札、移動先の順に選んでください。' : '出す順に手札を選んでください。'}
        </small>
      {/if}
    </div>
    <div class="row">
      <button class="icon" aria-label="数譜入力" title="数譜入力" on:click={openNotation}>
        <Keyboard size={20} />
      </button>
      <button
        class="icon"
        disabled={!tokens.length}
        aria-label="1つ戻す"
        title="1つ戻す"
        on:click={undo}
      >
        <CornerUpLeft size={20} />
      </button>
      <button
        class="icon"
        disabled={!tokens.length}
        aria-label="選択を解除"
        title="選択を解除"
        on:click={clear}
      >
        <X size={20} />
      </button>
    </div>
  </div>
  {#if made.needs.length}
    <div class="row">
      {#each made.needs as idx (idx)}
        {@const pos = tokens.indexOf(idx)}
        <label class="row joker">
          {indices.indexOf(idx) + 1}枚目のX
          <select bind:value={declared[idx]}>
            <option value={undefined} disabled>値を宣言</option>
            {#each Array(14) as _, val}
              <option value={val} disabled={val === 0 && (pos === 0 || !numeric(tokens[pos - 1]))}>
                {val}
              </option>
            {/each}
          </select>
        </label>
      {/each}
    </div>
  {/if}
  <div class="spread handinfo">
    <h2>手札　<span class="num">{hand.length}枚</span></h2>
    <div class="row">
      <select
        class="sort"
        aria-label="手札の順序"
        bind:value={sort}
        on:change={() => {
          sorting = false
          dragging = undefined
        }}
      >
        <option value="asc">昇順</option><option value="desc">降順</option><option value="suit">
          スート順
        </option><option value="manual">手動</option>
      </select>
      <button
        class:active={sorting}
        aria-pressed={sorting}
        on:click={() => {
          sorting = !sorting
          dragging = undefined
        }}
      >
        {sorting ? '並べ替え完了' : '並べ替え'}
      </button>
      <button
        aria-label="操作の説明"
        title="操作の説明"
        class="icon"
        on:click={() => options.showModal()}
      >
        <CircleHelp size={16} />
      </button>
    </div>
  </div>
  <div class="hand" bind:clientWidth={width}>
    {#each sortedHand as i (i)}
      {@const n = indices.indexOf(i)}
      <button
        class="bare card-btn"
        class:target={sorting && dragging === i}
        bind:this={buttons[i]}
        aria-pressed={n !== -1}
        draggable={$prefs.dragSort}
        on:dragstart={(e) => {
          if (!$prefs.dragSort) return e.preventDefault()
          e.dataTransfer?.setData('text/plain', String(i))
          dragging = i
        }}
        on:dragover|preventDefault
        on:drop|preventDefault={() => place(i)}
        on:dragend={() => (dragging = undefined)}
        on:click={() => select(i)}
      >
        <Card card={hand[i]} size={cardSize} selected={n !== -1} />
        {#if n !== -1}<span class="order num">{n + 1}</span>
        {:else if mine && view.drew && view.log.at(-1)?.action.type === 'draw' && i === hand.length - 1}<span
            class="order"
          >
            引
          </span>{/if}
      </button>
    {/each}
  </div>
  <div class="actions">
    {#if settings.factors && !classic}
      {#if factors}
        <button on:click={() => (tokens = tokens.slice(0, tokens.indexOf('=')))}>式を外す</button>
        <button on:click={() => op('*')} disabled={!canSeparate(tokens, '*')}>×</button>
        <button on:click={() => op('^')} disabled={!canSeparate(tokens, '^')}>指数</button>
      {:else}
        <button on:click={() => op('=')} disabled={!canSeparate(tokens, '=')}>分解する</button>
      {/if}
    {/if}
    <div class="controls">
      {#if !classic}<button on:click={() => act('draw')} disabled={disabled || !canDraw}>
          {view.noDraw ? 'ドロー不可' : view.drew && mine ? 'ドロー済み' : '引く'}
        </button>{/if}
      <button on:click={() => act('pass')} {disabled}>パス</button>
      <button class="primary" on:click={() => act('play')} disabled={disabled || !playable}>
        出す
      </button>
    </div>
  </div>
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

<dialog bind:this={notation} aria-label="数譜入力">
  <form class="stack" on:submit|preventDefault={parseNotation}>
    <div class="spread">
      <h2>数譜入力</h2>
      <button type="button" class="icon" aria-label="閉じる" on:click={() => notation.close()}>
        <X size={20} />
      </button>
    </div>
    <label class="field">
      札の並び
      <input
        bind:this={manualInput}
        bind:value={written}
        required
        maxlength="1024"
        placeholder="QK"
        autocomplete="off"
        autocapitalize="characters"
        spellcheck="false"
      />
    </label>
    <small class="muted">
      A、2〜9、T、J、Q、K、Xの順に札を表します。{#if settings.factors && !classic}合成数出しは <span
          class="num"
        >
          6=2*3
        </span>
        や <span class="num">8=2^3</span> のように入力します。{/if}
      {#if !classic}Xの宣言は <span class="num">X3|X=2</span> のように追加できます。{/if}
    </small>
    <small>
      手札の選択だけを変更します。{#if room.timer?.deadline}入力中も時計は進みます。{/if}
    </small>
    {#if mistake}<p class="error" role="alert">{mistake}</p>{/if}
    <button class="primary">札を選択</button>
  </form>
</dialog>
<dialog bind:this={options} aria-label="手札の操作">
  <div class="stack">
    <div class="spread">
      <h2>手札の操作</h2>
      <button class="icon" aria-label="閉じる" on:click={() => options.close()}>
        <X size={20} />
      </button>
    </div>
    <p>札を押すと選択、もう一度押すと解除します。相手が考えている間も出す札を用意できます。</p>
    {#if settings.factors && !classic}
      <p>
        合成数出しは、数を作って「分解する」を押し、残りの札で式を作ります。「×」で次の素因数、「指数」で累乗を入力します。
      </p>
    {/if}
    <p>
      手札の順序を変えるには、「並べ替え」を押し、移動する札、移動先の札の順に選んでください。{#if $prefs.dragSort}ドラッグでも移動できます。{/if}
    </p>
    {#if $prefs.keys}
      <dl>
        <dt>札</dt>
        <dd>A〜K、1〜9、0またはT、X</dd>
        <dt>出す</dt>
        <dd>{$prefs.playKey}</dd>
        <dt>パス</dt>
        <dd>{$prefs.passKey}</dd>
        {#if !classic}<dt>引く</dt>
          <dd>{$prefs.drawKey}</dd>{/if}
        <dt>取り消し</dt>
        <dd>Backspace、Escで全解除</dd>
        <dt>並べ替え</dt>
        <dd>札にフォーカスしてAlt＋左右キー</dd>
      </dl>
    {/if}
    <a href="#/settings" target="_blank" rel="noopener">環境設定でキーや確認方法を変更</a>
  </div>
</dialog>

<style>
  .composer {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 12px;
  }
  .preview {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    min-width: 0;
    padding: 8px 12px;
    min-height: 64px;
    background: var(--surface);
    border-radius: var(--radius);
  }
  .preview > .row {
    flex-wrap: nowrap;
    flex: none;
  }
  .expression {
    min-width: 0;
  }
  .expression .num:not(span) {
    font-size: var(--xl);
    line-height: 1.4;
    font-weight: 700;
    padding-top: 4px;
  }
  .expression small {
    display: block;
    overflow: auto;
  }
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
  .joker {
    font-size: var(--sm);
    font-weight: 700;
  }
  .joker select {
    width: auto;
  }
  .card-btn {
    position: relative;
    cursor: pointer;
    -webkit-user-select: none;
    user-select: none;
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
  .card-btn.target,
  .active {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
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
    .hand {
      justify-content: center;
    }
    .controls {
      flex: 1 1 212px;
    }
    .controls button {
      padding-inline: 8px;
    }
    .actions button {
      font-size: var(--sm);
    }
    .composer {
      gap: 8px;
    }
    .controls button {
      min-width: 0;
      flex: 1;
    }
    .controls button.primary {
      min-width: 0;
      flex: 1.5;
    }
    .preview {
      padding: 8px;
    }
    .preview button {
      width: 36px;
      min-height: 36px;
    }
  }
</style>
