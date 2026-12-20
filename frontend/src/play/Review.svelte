<script lang="ts">
  import { features } from '../features'
  import { cardsOnly } from './mode'
  import {
    ChevronLeft,
    ChevronRight,
    ChevronsLeft,
    ChevronsRight,
    Pause,
    Play,
  } from 'lucide-svelte'
  import { onDestroy } from 'svelte'
  import { call, numberInfo, online, route, toast, prefs } from '../app'
  import Card from '../Card.svelte'
  import { planLink } from '../plans/model'
  import { practiceParts } from '../numbers/practice-parts'
  import { editPosition } from '../numbers/api'
  import type { Review, Action } from '../rules/types'
  import { branch, botLevels, levels, type Active } from './api'
  import Variation from './Variation.svelte'
  import Share from './Share.svelte'
  import RuleLink from './RuleLink.svelte'
  import Score from './Score.svelte'
  import Stage from './Stage.svelte'
  import Played from './Played.svelte'
  import { decisionReader, knowledge, type Annotation, type Decision } from './scan'
  import ReviewCandidates from './ReviewCandidates.svelte'
  import Knowledge from './Knowledge.svelte'
  import { saveScore } from './download'
  import { activeSeat, eventLabel } from './draft'
  import { queueRefresh } from './refresh'
  import { positionLabel, replayPath } from './replay'

  export let room: Active
  export let secret: string

  let variation: { first?: Action; line?: Action[]; hidden: boolean } | undefined
  let history: number[][] = []
  function tryLine(first?: Action, line?: Action[]) {
    if (busy || !pos || index !== cursor || pos.view.finished) return
    pause()
    variation = { first, line, hidden: masked }
  }
  function closeVariation() {
    variation = undefined
    window.scrollTo(0, 0)
  }
  let pos: Review | undefined
  let cursor = -1
  let busy = false
  let error = ''
  let auto = false
  let predict = $route[3] === 'hand'
  let level = 3
  let seat = -1
  let starting = false
  let revealed = false
  let timer = 0
  let interval = $prefs.replayMs
  let board: HTMLDivElement
  let nextPanel: HTMLElement
  const cache = new Map<number, Review>()

  const len = room.view.log.length
  let repertoire = $prefs.reviewLevel
  let loadedLevel = repertoire
  let notes = new Map<number, Annotation>()
  let visibleRows: number[] = []
  let commentError = false
  $: read = readerFor(repertoire)
  function readerFor(level: number) {
    return decisionReader((indices) =>
      call<Decision[]>('play.decisions', { id: room.id, key, level, indices }),
    )
  }
  const comments = queueRefresh(async () => {
    const current = read
    commentError = false
    const rows = visibleRows.filter((i) => !notes.has(i))
    for (let first = 0; first < rows.length; first += 8) {
      if (!$online || challenge || variation || current !== read || !comments.active) return
      try {
        const result = await current(rows.slice(first, first + 8))
        if (current !== read || !comments.active) return
        for (const row of result) notes.set(row.index, row)
        notes = new Map(notes)
      } catch {
        if (current === read && comments.active) commentError = true
        return
      }
    }
  })
  onDestroy(comments.stop)
  $: if ($online && !challenge && !variation && visibleRows.length) void comments.load(repertoire)
  const marked = new Set(
    room.view.log.flatMap((record, i) =>
      record.penalty || record.disqualified || record.action.type === 'timeout' ? [i] : [],
    ),
  )
  $: flagged = new Set([
    ...marked,
    ...Array.from(notes).flatMap(([i, d]) => (d.mistake ? [i] : [])),
  ])
  function chooseKnowledge(n: number) {
    if (busy || n === repertoire || !$online) return
    pause()
    cache.clear()
    notes = new Map()
    repertoire = n
    void queue.load()
  }
  const classic = cardsOnly(room.config.settings)
  $: key = room.config.access === 'private' ? room.key || secret : ''
  let index = Math.min(len, Math.max(0, Math.floor(Number($route[2]) || 0)))
  $: challenge = predict && index < len
  $: path = replayPath(room.id, index, challenge, key)
  $: if (cursor === index && !error) syncAddress(index, challenge)
  $: next = room.view.log[cursor]
  $: masked = challenge && !revealed
  $: visibleSeats =
    masked && pos
      ? (pos.visibleSeats ?? (room.config.settings.openHands ? null : [pos.view.turn]))
      : null
  const queue = queueRefresh(async () => {
    if (index !== cursor || error || loadedLevel !== repertoire) await load(index)
  })
  $: if ($online || cache.has(index)) void queue.load(index)
  $: if (auto && !busy && cursor === index) schedule(index, interval)
  onDestroy(() => clearTimeout(timer))
  onDestroy(queue.stop)
  function syncAddress(i: number, hidden: boolean) {
    // Seeks update the current history entry. A private invitation key must
    // never be added to the address unless this URL already contained one.
    const prefix = '#/replay/' + room.id
    if (location.hash !== prefix && !location.hash.startsWith(prefix + '/')) return
    const original = room.config.access === 'private' ? encodeURIComponent(secret) : ''
    const hash = '#' + replayPath(room.id, i, hidden, original)
    if (hash === location.hash) return
    try {
      window.history.replaceState(window.history.state, '', hash)
    } catch {
      // Some browsers throttle rapid history edits while scrubbing.
    }
  }
  function jump(element: HTMLElement) {
    pause()
    element?.focus({ preventScroll: true })
    element?.scrollIntoView({ block: 'start' })
  }
  function schedule(i: number, delay: number) {
    clearTimeout(timer)
    if (i >= len) {
      auto = false
      return
    }
    timer = window.setTimeout(() => seek(i + 1, false), delay)
  }
  function seek(i: number, manual = true) {
    i = Math.max(0, Math.min(len, i))
    if (!$online && !cache.has(i)) {
      pause()
      toast('この局面は未取得です。再接続後にご確認ください。', true)
      return
    }
    if (manual) pause()
    if (i !== index) {
      revealed = false
      seat = -1
    }
    index = i
  }
  async function start() {
    if (!$online || !pos || busy || index !== cursor || pos.view.finished || starting) return
    pause()
    starting = true
    try {
      await branch(room.id, key, index, level, masked || seat < 0 ? pos.view.turn : seat)
    } catch (e) {
      toast((e as Error).message, true)
    } finally {
      starting = false
    }
  }
  async function load(i: number) {
    const requested = repertoire
    busy = true
    error = ''
    try {
      let data = cache.get(i)
      if (!data) {
        const result = await call<Review & { history?: number[][] }>('play.review', {
          id: room.id,
          key,
          index: i,
          history: !history.length,
          level: requested,
        })
        if (requested !== repertoire || !queue.active) return
        if (result.history) history = result.history
        data = result
        cache.set(i, data)
        if (i < len)
          notes = new Map(notes).set(i, {
            comment: data.comment ?? '',
            mistake: data.mistake,
          })
        if (cache.size > 24) cache.delete(cache.keys().next().value!)
      }
      if (!queue.active || i !== index) return
      pos = data
      loadedLevel = requested
      cursor = i
    } catch (e) {
      if (queue.active && i === index) {
        pause()
        if (!$online && pos) {
          // A disconnect during a seek must not relabel the last loaded
          // position or hide all the locally available moves.
          index = cursor
        } else error = (e as Error).message
      }
    } finally {
      busy = false
    }
  }
  function pause() {
    auto = false
    clearTimeout(timer)
  }
  function inspect(value: string) {
    pause()
    numberInfo(value)
  }
  function edit() {
    if (!pos || pos.view.finished) return
    const v = pos.view
    const seats = v.hands.map((_, i) => i).filter((i) => activeSeat(v, i))
    let field = v.field
    if (field) field = { ...field, seat: seats.indexOf(field.seat) }
    if (field && field.seat < 0) {
      if (!confirm('場の札を出した人はすでに上がっています。場を流して開きますか？')) return
      field = null
    }
    try {
      editPosition(
        {
          settings: room.config.settings,
          hands: seats.map((i) => v.hands[i]),
          deck: pos.deck,
          field,
          turn: seats.indexOf(v.turn),
          revolution: v.revolution,
        },
        seats.length === v.hands.length ? room.view.log.slice(cursor, cursor + 32) : undefined,
      )
    } catch {
      toast('局面を保存できません。ブラウザの空き容量を確認してください。', true)
    }
  }
  function keydown(e: KeyboardEvent) {
    if (
      variation ||
      !$prefs.keys ||
      e.ctrlKey ||
      e.metaKey ||
      e.altKey ||
      e.isComposing ||
      document.querySelector('dialog[open]')
    )
      return
    if ((e.target as Element)?.closest('input,textarea,select')) return
    if (e.key === 'ArrowLeft') seek(index - 1)
    else if (e.key === 'ArrowRight') seek(index + 1)
    else if (e.key === 'Home') seek(0)
    else if (e.key === 'End') seek(len)
    else return
    e.preventDefault()
  }
</script>

<svelte:window on:keydown={keydown} />

{#if variation && pos}
  <Variation
    {room}
    start={cursor}
    position={pos}
    secret={key}
    actual={history}
    first={variation.first}
    sequence={variation.line}
    {repertoire}
    challenge={variation.hidden}
    close={closeVariation}
  />
{:else}
  <div class="page">
    <div class="spread">
      <div class="stack identity">
        <div class="row title">
          <h1>局後検討</h1>
          <a href={'#/room/' + room.id + (key ? '/' + key : '')}>結果へ</a>
        </div>
        <div class="row">
          <small class="muted">{room.label} ・ 第{room.round}局</small>
          <RuleLink {room} {pause} compact reuse />
        </div>
      </div>
      <div class="row share">
        <Share
          {path}
          share
          beforeShare={pause}
          label={challenge ? '出題リンクをコピー' : '局面リンクをコピー'}
        />
        <button class="link" on:click={() => saveScore(room)}>数譜を保存</button>
      </div>
    </div>

    {#if error}
      <div class="row">
        <span class="error">{error}</span><button on:click={() => queue.load()}>再読み込み</button>
      </div>
    {:else if !pos}
      <p class="empty">局面を確認しています。</p>
    {:else}
      <div class="layout">
        <div class="stack board" tabindex="-1" bind:this={board}>
          <Stage {inspect} view={pos.view} players={room.players} config={room.config} />
          <div class="stack playback">
            <input
              type="range"
              min="0"
              max={len}
              value={index}
              aria-label="局面"
              on:input={(e) => {
                seek(+e.currentTarget.value)
                e.currentTarget.value = String(index)
              }}
            />

            <div class="spread controls">
              <div class="row steps">
                <button disabled={!index} class="icon" on:click={() => seek(0)} aria-label="最初へ">
                  <ChevronsLeft size={20} />
                </button>
                <button
                  disabled={!index}
                  class="icon"
                  on:click={() => seek(index - 1)}
                  aria-label="1手戻る"
                >
                  <ChevronLeft size={20} />
                </button>
                <button
                  class="icon primary"
                  on:click={() => {
                    auto = !auto
                    if (auto && index === len) seek(0, false)
                    if (!auto) clearTimeout(timer)
                  }}
                  aria-label={auto ? '停止' : '再生'}
                >
                  {#if auto}<Pause size={20} />{:else}<Play size={20} />{/if}
                </button>
                <button
                  disabled={index >= len}
                  class="icon"
                  on:click={() => seek(index + 1)}
                  aria-label="1手進む"
                >
                  <ChevronRight size={20} />
                </button>
                <button
                  disabled={index >= len}
                  class="icon"
                  on:click={() => seek(len)}
                  aria-label="最後へ"
                >
                  <ChevronsRight size={20} />
                </button>
              </div>
              <div class="row timing">
                <label class="row num counter">
                  <input
                    type="number"
                    aria-label="手数を指定"
                    value={index}
                    min="0"
                    max={len}
                    on:change={(e) => {
                      seek(Math.floor(e.currentTarget.valueAsNumber || 0))
                      e.currentTarget.value = String(index)
                    }}
                  />
                  / {len}手
                </label>
                <select bind:value={interval} aria-label="1手の再生時間">
                  <option value={3000}>3秒</option><option value={1500}>1.5秒</option><option
                    value={750}
                  >
                    0.75秒
                  </option>
                </select>
              </div>
            </div>

            <div class="spread options">
              <label class="check">
                <input
                  type="checkbox"
                  bind:checked={predict}
                  on:change={() => {
                    pause()
                    revealed = false
                    seat = -1
                  }}
                />
                次の手を隠して考える
              </label>

              <button class="link mobile" on:click={() => jump(nextPanel)}>
                {next ? '次の手へ' : '終局へ'}
              </button>
            </div>
          </div>

          <section class="stack hands">
            <div class="spread">
              <h2>
                {visibleSeats?.length === 1 && !pos.visibleHands
                  ? '手番の人の手札'
                  : visibleSeats
                    ? '見えている手札'
                    : '全員の手札'}
              </h2>
              {#if !pos.view.finished}
                <button disabled={busy || cursor !== index || !$online} on:click={() => tryLine()}>
                  {masked ? '札を選んで答える' : '別の手を試す'}
                </button>
              {/if}
            </div>
            {#each pos.view.hands as hand, i}
              {@const known =
                !visibleSeats || visibleSeats.includes(i)
                  ? hand
                  : pos.visibleHands?.[i]?.filter((c) => c !== '?')}
              {#if known && (known.length || !visibleSeats || visibleSeats.includes(i))}
                <div class="hand">
                  <div class="row" class:accent={i === pos.view.turn && !pos.view.finished}>
                    <b>{room.players[i].name}</b><small class="muted">{hand.length}枚</small>
                  </div>
                  <div class="cards">
                    {#each known as card}<Card {card} size={(40 * $prefs.cardSize) / 100} />{/each}
                  </div>
                </div>
              {/if}
            {/each}

            {#if !masked && pos.deck.length}
              <details on:toggle={pause}>
                <summary>山札　{pos.deck.length}枚</summary>
                <div class="cards">
                  {#each pos.deck as card}<Card {card} size={(36 * $prefs.cardSize) / 100} />{/each}
                </div>
              </details>
            {/if}
          </section>
        </div>

        <aside class="page" aria-busy={busy} bind:this={nextPanel} tabindex="-1">
          <section class="panel stack actual">
            <div class="spread">
              <h2>{next ? (masked ? '次の手' : '本譜の次の手') : '終局'}</h2>
              {#if next}<small class="muted num">{cursor + 1}手目</small>{/if}
              <button class="link mobile" on:click={() => jump(board)}>再生位置へ</button>
            </div>
            {#if masked}
              <p>{room.players[pos.view.turn].name}の手番です。どの札を使いますか？</p>
              <button
                disabled={busy || cursor !== index}
                on:click={() => {
                  pause()
                  revealed = true
                }}
              >
                次の手と候補を見る
              </button>
              <small class="muted">
                出題リンクでは手番の人から見える札だけを表示します。答えはいつでも確認できます。
              </small>
            {:else if next}
              <div class="row">
                <b>{room.players[next.seat].name}</b>
                <span class:error={next.penalty || next.disqualified}>{eventLabel(next)}</span>
                {#if pos.mistake}<strong class="error">見直したい手</strong>{/if}
              </div>
              {#if next.action.type === 'play'}
                <div class="row played">
                  <Played
                    action={next.action}
                    {classic}
                    base={room.config.settings.base}
                    size={(36 * $prefs.cardSize) / 100}
                  />
                </div>
              {/if}
              {#if classic || room.config.settings.base !== 10 || next.text !== next.value}
                <small class="muted num scroll">数譜　{next.text}</small>
              {/if}
              {#if pos.comment}<p>{pos.comment}</p>{/if}
              {#if features.learn && !classic && room.config.settings.base === 10 && practiceParts(next).length}
                {#key cursor}
                  <details class="practice" on:toggle={pause}>
                    <summary>本譜の手で練習</summary>
                  </details>
                {/key}
              {/if}
            {:else}
              <strong>
                {room.view.team
                  ? room.view.rank[0] % 2
                    ? 'B組'
                    : 'A組'
                  : room.players[room.view.rank[0]].name}の勝ち
              </strong>
            {/if}
          </section>

          {#if next && !masked}
            <section class="stack candidates" aria-labelledby="candidates-heading">
              <div class="spread">
                <h2 id="candidates-heading">この局面の候補</h2>
                <label class="row">
                  知識の範囲
                  <select
                    aria-label="候補手の知識の範囲"
                    value={repertoire}
                    disabled={busy || !$online}
                    on:change={(e) => chooseKnowledge(Number(e.currentTarget.value))}
                  >
                    {#each levels.slice(1) as title, i}<option value={i + 1}>{title}</option>{/each}
                  </select>
                </label>
              </div>
              <small class="muted">
                {classic ? 'そのレベルの候補探索で見つけた手を表示します。' : knowledge[repertoire]}
              </small>

              {#key [cursor, loadedLevel].join(':')}
                <ReviewCandidates
                  position={pos}
                  actual={next.action}
                  settings={room.config.settings}
                  busy={busy || cursor !== index}
                  {pause}
                  {inspect}
                  {tryLine}
                />
              {/key}
              {#key cursor}
                <Knowledge
                  {room}
                  secret={key}
                  index={cursor}
                  current={pos}
                  level={loadedLevel}
                  busy={busy || cursor !== index}
                  {pause}
                  {inspect}
                  {tryLine}
                />
              {/key}
            </section>
          {/if}
        </aside>
      </div>

      {#if !challenge}
        <section class="page block" aria-labelledby="flow-heading">
          <div class="spread">
            <div class="row">
              <h2 id="flow-heading">対局の流れ</h2>
              <small class="muted">{positionLabel(cursor, len)}</small>
            </div>
            <button class="link" on:click={() => jump(board)}>再生位置へ戻る</button>
          </div>
          <Score {room} {seek} {index} {flagged} {notes} bind:visibleRows />
          {#if commentError}
            <button class="link" on:click={() => comments.load()} disabled={!$online}>
              手の解説を再読み込み
            </button>
          {/if}
        </section>
      {/if}

      {#if !pos.view.finished}
        <div class="block">
          <section class="panel stack">
            <h2>この局面から指し直す</h2>
            <div class="row restart">
              {#if !masked}
                <label class="field">
                  自分の席
                  <select bind:value={seat}>
                    <option value={-1}>
                      手番の人{room.me === pos.view.turn ? '（自分）' : ''}
                    </option>
                    {#each room.players as p, i}
                      {#if i !== pos.view.turn && activeSeat(pos.view, i)}
                        <option value={i}>{p.name}{room.me === i ? '（自分）' : ''}</option>
                      {/if}
                    {/each}
                  </select>
                </label>
              {/if}
              <label class="field">
                相手の強さ
                <select bind:value={level}>
                  {#each botLevels(room.config.settings) as name, i}
                    <option value={i + 1}>{name}</option>
                  {/each}
                </select>
              </label>
              <button
                class="primary"
                disabled={!$online || busy || starting || cursor !== index}
                on:click={start}
              >
                そのまま指す
              </button>
            </div>
            <small class="muted">
              {room.players[masked || seat < 0 ? pos.view.turn : seat]
                .name}の席で、ほかの人をbotに替えて練習します。{room.config.settings.openHands
                ? '手札の公開範囲は元のルールと同じです。'
                : '相手の手札と山札は伏せます。'}
            </small>
            {#if features.learn && !masked}
              <div>
                <button
                  class="link"
                  disabled={busy || starting || cursor !== index}
                  on:click={edit}
                >
                  局面エディタで調整する
                </button>
                {#if !classic && room.config.settings.base === 10}
                  {@const handPlan = planLink(
                    pos.view.hands[seat < 0 ? pos.view.turn : seat],
                    pos.view.revolution,
                  )}
                  {#if handPlan}
                    <div>
                      <a href={handPlan} target="_blank" rel="noopener">
                        この手札で組み切りを練習
                      </a>
                    </div>
                    <small class="muted">標準ルールで場を空にして、別のタブで開きます。</small>
                  {/if}
                {/if}
              </div>
            {/if}
          </section>
        </div>
      {/if}
    {/if}
  </div>
{/if}

<style>
  .identity {
    gap: 4px;
  }
  .title {
    gap: 16px;
  }
  .title a {
    font-size: var(--sm);
  }
  .share {
    gap: 8px 16px;
  }
  .layout {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(304px, 40%);
    gap: 32px;
    align-items: start;
  }
  .block {
    border-top: 2px solid var(--line);
    padding-top: 24px;
  }
  .board,
  aside {
    scroll-margin-top: 16px;
  }
  .playback,
  .actual {
    gap: 8px;
  }
  .options,
  .controls {
    gap: 4px 12px;
  }
  .options,
  .controls select,
  .candidates label,
  .candidates select,
  .practice,
  .hands details {
    font-size: var(--sm);
  }
  .options button {
    min-height: 32px;
  }
  .controls select,
  .candidates select {
    width: auto;
  }
  .steps,
  .counter {
    gap: 4px;
  }
  .counter input {
    width: 76px;
    padding-inline: 8px;
  }
  .hands,
  .candidates {
    gap: 12px;
  }
  .candidates .spread {
    gap: 8px;
  }
  .hand {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 4px;
  }
  .cards {
    display: flex;
    gap: 4px;
    flex-wrap: wrap;
  }
  .hands details .cards {
    margin-top: 8px;
  }
  .actual {
    padding: 16px;
  }
  .played {
    gap: 4px 16px;
    font-size: var(--lg);
  }
  .restart {
    align-items: end;
  }
  .restart label {
    flex: 1 1 9rem;
    min-width: 0;
  }
  .restart select {
    font-size: var(--sm);
  }
  .mobile {
    display: none;
  }
  @media (max-width: 767px) {
    .layout {
      grid-template-columns: minmax(0, 1fr);
      gap: 24px;
    }
    .title,
    .share {
      justify-content: space-between;
    }
    .identity,
    .share {
      width: 100%;
    }
    .steps button {
      width: 40px;
      min-height: 44px;
      flex: 1;
    }
    .steps,
    .timing {
      width: 100%;
      justify-content: space-between;
    }
    .mobile {
      display: flex;
    }
  }
</style>
