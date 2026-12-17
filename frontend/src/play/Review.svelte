<script lang="ts">
  import { cardsOnly } from './mode'
  import {
    ChevronLeft,
    ChevronRight,
    ChevronsLeft,
    ChevronsRight,
    Pause,
    Play,
  } from 'lucide-svelte'
  import { onDestroy, tick } from 'svelte'
  import { call, numberInfo, online, route, toast, prefs } from '../app'
  import Card from '../Card.svelte'
  import { planLink } from '../plans/model'
  import PracticeMove from '../numbers/PracticeMove.svelte'
  import { editPosition } from '../numbers/api'
  import type { Review, Action } from '../rules/types'
  import { branch, levels, type Active } from './api'
  import Variation from './Variation.svelte'
  import Share from './Share.svelte'
  import { fromGame } from '../rules/from-game'
  import { openRuleEditor } from '../rules/launch'
  import RuleLink from './RuleLink.svelte'
  import Score from './Score.svelte'
  import Stage from './Stage.svelte'
  import Played from './Played.svelte'
  import ReviewNotes from './ReviewNotes.svelte'
  import ReviewScan from './ReviewScan.svelte'
  import { knowledge, type Decision } from './scan'
  import { notation } from '../numbers/notation'
  import ReviewSearch from './ReviewSearch.svelte'
  import SuggestedMove from './SuggestedMove.svelte'
  import Knowledge from './Knowledge.svelte'
  import { saveScore } from './download'
  import { eventLabel } from './draft'
  import { queueRefresh } from './refresh'
  import { replayPath, swing } from './replay'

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
  let followed = room.me ?? 0
  let auto = false
  let predict = $route[3] === 'hand'
  let level = 3
  let seat = -1
  let starting = false
  let moving = false
  let revealed = false
  let timer = 0
  let interval = $prefs.replayMs
  let controls: HTMLDivElement
  let nextPanel: HTMLElement
  let restart: HTMLElement
  const cache = new Map<number, Review>()

  const len = room.view.log.length
  let repertoire = $prefs.reviewLevel
  let loadedLevel = repertoire
  let scanSeat = room.me ?? -1
  let scanOpen = false
  let decisions = new Map<number, Decision>()
  let visited = new Set<number>()
  const marked = new Set(
    room.view.log.flatMap((record, i) =>
      record.penalty || record.action.type === 'timeout' ? [i] : [],
    ),
  )
  $: flagged = new Set([
    ...marked,
    ...visited,
    ...Array.from(decisions.values())
      .filter((d) => d.mistake)
      .map((d) => d.index),
  ])
  function chooseKnowledge(n: number) {
    if (busy || n === repertoire || !$online) return
    pause()
    cache.clear()
    decisions = new Map()
    visited = new Set()
    repertoire = n
    void queue.load()
  }
  async function inspectDecision(i: number, hide: boolean) {
    if (!$online && !cache.has(i)) {
      toast('この局面は未取得です。再接続後にご確認ください。', true)
      return
    }
    predict = hide
    revealed = false
    seek(i)
    await tick()
    jump(controls)
  }
  const classic = cardsOnly(room.config.settings)
  $: key = room.config.access === 'private' ? room.key || secret : ''
  let index = Math.min(len, Math.max(0, Math.floor(Number($route[2]) || 0)))
  $: challenge = predict && index < len
  $: path = replayPath(room.id, index, challenge, key)
  $: if (cursor === index && !error) syncAddress(index, challenge)
  $: next = room.view.log[cursor]
  $: cases =
    pos && !masked && cursor === index
      ? fromGame(
          pos.view,
          room.view.log,
          cursor,
          pos.candidates.map((c) => c.action),
        )
      : []
  $: masked = challenge && !revealed
  $: visibleSeats =
    masked && pos
      ? (pos.visibleSeats ?? (room.config.settings.openHands ? null : [pos.view.turn]))
      : null
  const queue = queueRefresh(async () => {
    if (index !== cursor || error || loadedLevel !== repertoire) await load(index)
  })
  $: if ($online || cache.has(index)) void queue.load(index)
  $: points = history.map((rates, i) => x(i) + ',' + y(rates[followed])).join(' ')
  $: change = swing(room.view.log, history, followed)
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
        if (data.mistake) visited = new Set(visited).add(i)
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
  function x(i: number) {
    return 52 + (340 * i) / Math.max(1, len)
  }
  function pause() {
    auto = false
    clearTimeout(timer)
  }
  async function useRecord() {
    if (moving || busy || masked || room.players.length > 16 || cursor !== index) return
    moving = true
    pause()
    try {
      const pos =
        cache.get(0) ??
        (await call<Review>('play.review', { id: room.id, key, index: 0, level: 1 }))
      if (!queue.active || masked) return
      const { hands, field, turn, revolution, drew } = pos.view
      if (
        drew ||
        pos.deck.length > 1024 ||
        hands.some((h) => !h.length || h.length > 128 || h.includes('?')) ||
        pos.deck.includes('?')
      )
        throw new Error('この配札は試し対局で再現できません。単独の手の判定をご利用ください。')
      openRuleEditor(room.config.settings, 'edit', '本譜と同じ配札', hands.length, undefined, {
        initial: { hands, field, turn, revolution, deck: pos.deck },
        steps: room.view.log.slice(0, 512),
        rank: room.view.rank,
        cursor: Math.min(512, index),
        complete: room.view.log.length <= 512,
      })
    } catch (e) {
      if (queue.active) toast((e as Error).message, true)
    } finally {
      moving = false
    }
  }
  function inspect(value: string) {
    pause()
    numberInfo(value)
  }
  function y(percent: number) {
    return 108 - percent
  }
  function edit() {
    if (!pos || pos.view.finished) return
    const v = pos.view
    const seats = v.hands.map((_, i) => i).filter((i) => !v.rank.includes(i) && !v.left.includes(i))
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
      <div>
        <h1>局後検討</h1>
        <div class="row">
          <small class="muted">{room.label} ・ 第{room.round}局</small>
          <RuleLink {room} {pause} compact reuse />
        </div>
      </div>
      <div class="row">
        <Share
          {path}
          share
          beforeShare={pause}
          label={challenge ? '出題リンクをコピー' : '局面リンクをコピー'}
        />
        <button on:click={() => saveScore(room)}>数譜を保存</button>
        <a class="button" href={'#/room/' + room.id + (key ? '/' + key : '')}>結果へ</a>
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
        <div class="stack">
          <Stage {inspect} view={pos.view} players={room.players} config={room.config} />
          <div class="controls" tabindex="-1" bind:this={controls}>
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
                class="icon"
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
          {#if challenge}<small class="muted">
              出題リンクを開くと、この手番の人から見える札だけで考えられます。終局済みのため、答えはいつでも確認できます。
            </small>{/if}
          {#if !pos.view.finished}
            <div class="row">
              <button disabled={busy || cursor !== index || !$online} on:click={() => tryLine()}>
                {masked ? '札を選んで答える' : '別の手を試す'}
              </button>
              <small class="muted">本譜を残して、1手ずつ戻せます。</small>
            </div>
          {/if}
          <div class="row mobile">
            <button class="link" on:click={() => jump(nextPanel)}>
              {next ? '次の手へ' : '終局・勝率へ'}
            </button>
            {#if !pos.view.finished}<button class="link" on:click={() => jump(restart)}>
                指し直しへ
              </button>{/if}
          </div>
          {#if !masked && room.view.finished && len && room.players.length <= 16}
            <details on:toggle={pause}>
              <summary>この対局の配札でルールを試す</summary>
              <div class="stack inside">
                <p>
                  ルールを変えて本譜をたどり、判定や手番が最初に変わるところで止まります。その局面から別の手も試せます。
                </p>
                <small>
                  全員の最初の手札、山札の順番と本譜の先頭512手までをこの画面から引き継ぎます。ルールの保存・共有にこの配札や本譜は含まれません。
                </small>
                <div>
                  <button
                    disabled={moving || busy || cursor !== index || (!$online && !cache.has(0))}
                    on:click={useRecord}
                  >
                    {moving ? '配札を準備中…' : '本譜を持ってルール作成へ'}
                  </button>
                </div>
              </div>
            </details>
          {/if}
          <ReviewNotes
            restore={(line) => tryLine(undefined, line)}
            id={room.id}
            index={cursor}
            total={len}
            {masked}
            {pause}
            {seek}
            disabled={busy || index !== cursor}
          />
          {#if !challenge}
            {#key repertoire}
              <ReviewScan
                {room}
                {history}
                secret={key}
                {repertoire}
                {pause}
                {chooseKnowledge}
                {busy}
                bind:decisions
                bind:opened={scanOpen}
                bind:seat={scanSeat}
                go={inspectDecision}
              />
            {/key}
            <ReviewSearch {room} {index} {flagged} {seek} {pause} />
          {/if}
          <div class="spread">
            <h2>
              {visibleSeats?.length === 1 && !pos.visibleHands
                ? '手番の人の手札'
                : visibleSeats
                  ? '見えている手札'
                  : '全員の手札'}
            </h2>
          </div>
          {#each pos.view.hands as hand, i}
            {@const known =
              !visibleSeats || visibleSeats.includes(i)
                ? hand
                : pos.visibleHands?.[i]?.filter((c) => c !== '?')}
            {#if known && (known.length || !visibleSeats || visibleSeats.includes(i))}
              <div>
                <div class="row">
                  <b>{room.players[i].name}</b><small class="muted">{hand.length}枚</small>
                </div>
                <div class="cards">
                  {#each known as card}<Card {card} size={40} />{/each}
                </div>
              </div>
            {/if}
          {/each}
          {#if !pos.view.finished}
            <section class="panel stack" tabindex="-1" bind:this={restart}>
              <h3>この局面から指し直す</h3>
              <div class="row restart">
                {#if !masked}
                  <label class="field">
                    自分の席
                    <select bind:value={seat}>
                      <option value={-1}>
                        手番の人{room.me === pos.view.turn ? '（自分）' : ''}
                      </option>
                      {#each room.players as p, i}
                        {#if i !== pos.view.turn && !pos.view.left.includes(i) && !pos.view.rank.includes(i)}
                          <option value={i}>{p.name}{room.me === i ? '（自分）' : ''}</option>
                        {/if}
                      {/each}
                    </select>
                  </label>
                {/if}
                <label class="field">
                  相手の強さ
                  <select bind:value={level}>
                    {#each levels.slice(1) as name, i}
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
              {#if !masked}
                <div>
                  <button
                    class="link"
                    disabled={busy || starting || cursor !== index}
                    on:click={edit}
                  >
                    局面エディタで調整する
                  </button>
                  {#if !cardsOnly(room.config.settings) && room.config.settings.base === 10}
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
          {/if}
          {#if !masked}
            <details>
              <summary>山札　{pos.deck.length}枚</summary>
              <div class="cards">
                {#each pos.deck as card}<Card {card} size={36} />{/each}
              </div>
            </details>
          {/if}
        </div>

        <aside class="page" aria-busy={busy}>
          <section class="panel stack" bind:this={nextPanel} tabindex="-1">
            <div class="spread">
              <h2>{next ? '次の手' : '終局'}</h2>
              <button class="link mobile" on:click={() => jump(controls)}>再生位置へ</button>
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
            {:else if next}
              <div>
                <div class="row">
                  <b>{room.players[next.seat].name}</b>
                  <small class="muted num">{cursor + 1}手目</small>
                </div>
                {#if next.action.type === 'play'}
                  <Played action={next.action} {classic} base={room.config.settings.base} />
                {/if}
                <div class="scroll num move">{next.text}</div>
                {#if pos.mistake}<strong class="error">見直したい手</strong>{/if}
                <small>{eventLabel(next)}</small>
                {#if pos.comment}<p>{pos.comment}</p>{/if}
                <div class="practice" on:toggle|capture={pause}>
                  <PracticeMove
                    move={next}
                    settings={room.config.settings}
                    reverse={pos.view.revolution}
                    title="本譜の手で練習"
                    newTab
                  />
                </div>
              </div>
              {#if cases.length}
                <details on:toggle={pause}>
                  <summary>ルールを変えて判定する</summary>
                  <p>
                    本譜と候補から出し札を{cases.length}通り、直近8手までの履歴と一緒に移します。手札の内訳と山札の順番は含めません。
                  </p>
                  <small>手番以外の手札枚数や上がり・パスの状況は再現しません。</small>
                  <div>
                    <button
                      disabled={busy}
                      on:click={() =>
                        openRuleEditor(
                          room.config.settings,
                          'edit',
                          '局後検討',
                          room.players.length,
                          cases,
                        )}
                    >
                      ルール作成へ
                    </button>
                  </div>
                </details>
              {/if}
              <div class="spread">
                <h3>この局面の候補</h3>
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
              {#key [cursor, loadedLevel].join(':')}
                {#each pos.candidates as candidate, i}
                  <div class="suggestion">
                    <SuggestedMove
                      {candidate}
                      {classic}
                      base={room.config.settings.base}
                      {inspect}
                      {pause}
                    >
                      <div class="practice">
                        <PracticeMove
                          move={candidate}
                          settings={room.config.settings}
                          reverse={pos.view.revolution}
                          title="この候補で練習"
                          newTab
                        />
                      </div>
                    </SuggestedMove>
                    <button
                      class="link try"
                      disabled={busy || index !== cursor || !$online}
                      on:click={() => tryLine(candidate.action)}
                    >
                      この手を試す
                    </button>
                    {#if candidate.line && candidate.line.length > 1}
                      {@const line = candidate.line}
                      <div class="follow">
                        <small>
                          {line.some((a) => a.type === 'pass')
                            ? '相手がパスした場合の上がり方'
                            : '上がりまでの手順'}
                        </small>
                        <div class="num scroll">{line.map(notation).join(' → ')}</div>
                        <button
                          class="link"
                          disabled={busy || index !== cursor || !$online}
                          on:click={() => tryLine(undefined, line)}
                        >
                          手順を卓で見る
                        </button>
                      </div>
                    {/if}
                    {#if candidate.reason !== pos.candidates[i + 1]?.reason}
                      <small class="muted">{candidate.reason}</small>
                    {/if}
                  </div>
                {:else}
                  <small class="muted">探索範囲内に候補がありません。</small>
                {/each}
              {/key}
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
          {#if !predict || index === len}
            {#if history[index]}
              <section class="graph">
                <div class="spread">
                  <h2>推定勝率</h2>
                  <strong class="accent num">{history[index][followed].toFixed(1)}%</strong>
                </div>
                <select bind:value={followed} aria-label="勝率を表示する人">
                  {#each room.players as p, i}<option value={i}>{p.name}</option>{/each}
                </select>
                <div class="plot">
                  <svg
                    viewBox="0 0 400 116"
                    role="img"
                    aria-label={room.players[followed].name + 'の推定勝率の推移'}
                  >
                    {#each [0, 50, 100] as line}
                      <text
                        x="44"
                        y={y(line) + 4}
                        text-anchor="end"
                        stroke="none"
                        fill="var(--muted)"
                        font-size="14"
                      >
                        {line}%
                      </text>
                      <line
                        x1="52"
                        x2="392"
                        y1={y(line)}
                        y2={y(line)}
                        stroke="var(--line)"
                      />{/each}
                    <polyline {points} fill="none" stroke="var(--accent)" stroke-linejoin="round" />
                    <line
                      x1={x(index)}
                      x2={x(index)}
                      y1="8"
                      y2="108"
                      stroke="var(--muted)"
                      stroke-dasharray="4 4"
                    />
                    <circle
                      cx={x(index)}
                      cy={y(history[index][followed])}
                      r="6"
                      fill="var(--accent)"
                    />
                  </svg>
                  <input
                    type="range"
                    min="0"
                    max={len}
                    value={index}
                    aria-label="勝率グラフで局面を選択"
                    aria-valuetext={index +
                      '手後、推定勝率' +
                      history[index][followed].toFixed(1) +
                      '%'}
                    on:input={(e) => seek(+e.currentTarget.value)}
                  />
                </div>
                {#if change}
                  <small>
                    上がりを除く出し手で最大の変化
                    <button class="link" on:click={() => change && seek(change.index)}>
                      {change.index + 1}手目（{change.delta > 0 ? '+' : ''}{change.delta.toFixed(
                        1,
                      )}ポイント）
                    </button>
                  </small>
                {/if}
                <small class="muted">
                  {pos.estimate || '残り枚数と手番から算出した目安です。'}
                </small>
              </section>
            {/if}
            <Score {room} {seek} {index} {flagged} />
          {/if}
        </aside>
      </div>
    {/if}
  </div>
{/if}

<style>
  .practice {
    font-size: var(--sm);
  }
  .practice :global(details) {
    margin-block: 4px;
  }
  .follow {
    grid-column: 1/-1;
    min-width: 0;
    padding: 8px 0;
    font-size: var(--sm);
  }
  .follow .num {
    white-space: nowrap;
    padding-block: 4px;
  }

  .layout {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(304px, 32%);
    gap: 24px;
    align-items: start;
  }
  .cards {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin-top: 8px;
  }
  .controls {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    flex-wrap: wrap;
  }
  .controls select {
    width: auto;
    font-size: var(--sm);
  }
  .steps {
    gap: 4px;
  }
  .counter {
    gap: 4px;
  }
  .counter input {
    width: 76px;
    padding-inline: 8px;
  }
  .restart {
    align-items: end;
  }
  .restart label {
    flex: 1 1 128px;
    min-width: 0;
  }
  .restart select {
    font-size: var(--sm);
  }
  .panel {
    gap: 12px;
  }
  .try {
    min-height: 32px;
    font-size: var(--sm);
  }
  .suggestion + .suggestion {
    margin-top: -4px;
  }
  .suggestion > small {
    display: block;
  }
  .graph {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 8px;
  }
  svg {
    display: block;
    width: 100%;
    stroke-width: 2;
  }
  .move {
    font-size: var(--sm);
  }
  .mobile {
    display: none;
  }
  .panel,
  .controls {
    scroll-margin-top: 16px;
  }
  .plot {
    position: relative;
  }
  .plot input {
    position: absolute;
    left: 13%;
    width: 85%;
    top: 0;
    height: 100%;
    margin: 0;
    padding: 0;
    opacity: 0;
    cursor: crosshair;
  }
  .plot:focus-within {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  @media (max-width: 767px) {
    .layout {
      grid-template-columns: minmax(0, 1fr);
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
