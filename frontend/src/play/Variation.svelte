<script lang="ts">
  import { cardsOnly } from './mode'
  import { onDestroy, onMount } from 'svelte'
  import { call, online, toast, numberInfo } from '../app'
  import type { Action, Review } from '../rules/types'
  import { branch, levels, type Active, type Send } from './api'
  import { query } from '../query'
  import LineMarks from './LineMarks.svelte'
  import { notePosition, type Note } from './notes'
  import { continuation, shift, variationLimit, type Line } from './variation'
  import { eventLabel } from './draft'
  import { saveFile } from './download'
  import Surface from './Surface.svelte'
  import Hand from './Hand.svelte'
  import Card from '../Card.svelte'
  import PracticeMove from '../numbers/PracticeMove.svelte'
  import Played from './Played.svelte'

  export let room: Active
  export let start: number
  export let position: Review
  export let secret: string
  export let actual: number[][]
  export let first: Action | undefined
  export let sequence: Action[] | undefined = undefined
  export let repertoire = 5
  export let challenge: boolean
  export let close: () => void

  const notes = query<Note[]>('stats.notes', { id: room.id })
  $: saved = $notes.data?.find((n) => n.index === start)
  const classic = cardsOnly(room.config.settings)
  const base = room.config.settings.base
  const begin = position.view.turn
  const initial = continuation(start, position, [position.winRates])
  const written = room.view.log[start]
  const buttons = ['A', 'B', 'C', 'D']
  let active = true
  let ready = !challenge
  let longest: Line = initial
  let current: Line = initial
  let focus = begin
  let busy = false
  let level = 3
  let error = ''
  let snapshots: Line[] = []
  let seat = -1
  let headline: HTMLHeadingElement
  $: pos = current.pos
  $: view = pos.view
  $: hand = view.turn
  $: len = current.actions.length
  $: tried = view.log.slice(start)
  $: end = len >= variationLimit
  $: sample = {
    ...room,
    timer: undefined,
    paused: false,
    view,
    practice: ready,
    me: hand,
    phase: 'playing' as const,
  }
  $: frozen = busy || !$online
  $: rate = pos.winRates[focus]
  $: stored = snapshots.some((s) => JSON.stringify(s.actions) === JSON.stringify(current.actions))
  $: available = room.players
    .map((_, i) => i)
    .filter((i) => !view.left.includes(i) && !view.rank.includes(i))
  onMount(() => {
    headline.focus({ preventScroll: true })
    headline.scrollIntoView({ block: 'start' })
    if (sequence?.length) void step(sequence)
    else if (first) void step([first])
  })
  onDestroy(() => {
    active = false
  })

  const send: Send = async (op, data) => {
    const input = data as { index: number; action: Action }
    if (op !== 'action' || !input?.action || input.index !== view.log.length || frozen || end)
      return false
    return step([...current.actions, input.action])
  }

  function setLine(next: Line) {
    current = next
    seat = -1
    if (next.actions.length) ready = true
    error = ''
  }
  async function step(line: Action[], replace = true) {
    if (frozen || line.length > variationLimit) return false
    if (!line.length) {
      setLine(initial)
      return true
    }
    busy = true
    error = ''
    try {
      const result = await call<Review & { history: number[][] }>('play.review', {
        id: room.id,
        key: secret,
        index: start,
        history: true,
        level: repertoire,
        line,
      })
      if (!active) return false
      if (result.view.log.length !== start + line.length) {
        throw new Error('手順を受け取れませんでした。アプリを開き直してください。')
      }
      const { history, ...review } = result
      const next = continuation(start, review, history.slice(start))
      if (replace) longest = next
      setLine(next)
      return true
    } catch (e) {
      if (active) error = (e as Error).message
      return false
    } finally {
      busy = false
    }
  }
  function seek(n: number) {
    if (busy || n < 0 || n > longest.actions.length) return
    if (n === longest.actions.length) setLine(longest)
    else if (n !== len) void step(longest.actions.slice(0, n), false)
  }
  function stash() {
    if (snapshots.length < buttons.length && !stored && len) snapshots = [...snapshots, current]
  }
  function restore(item: Line) {
    if (busy) return
    longest = item
    setLine(item)
  }
  function exportLine() {
    const rows = tried.map(
      (row, i) => start + i + 1 + '手目　' + room.players[row.seat].name + '　' + row.text,
    )
    const header = [
      'QK++　検討手順',
      room.label + ' 第' + room.round + '局　' + notePosition(start, room.view.log.length) + 'から',
    ]
    saveFile(
      new Blob([[...header, ...rows].join('\n') + '\n'], { type: 'text/plain;charset=utf-8' }),
      'qk-line-' + room.id + '-' + start + '.txt',
    )
  }
  async function practice() {
    if (frozen || view.finished) return
    busy = true
    try {
      await branch(room.id, secret, start, level, seat < 0 ? hand : seat, current.actions)
    } catch (e) {
      toast((e as Error).message, true)
    } finally {
      busy = false
    }
  }
</script>

<div class="page">
  <div class="spread">
    <div>
      <h1 bind:this={headline} tabindex="-1">別の手を試す</h1>
      <small class="muted">
        {room.label} ・ 本譜の{notePosition(start, room.view.log.length)}から ・ 候補は{levels[
          repertoire
        ]}
      </small>
    </div>
    <button on:click={close}>本譜に戻る</button>
  </div>
  <Surface room={sample} busy={frozen || end} {send} showNames wide inspect={numberInfo}>
    <div class="spread">
      <div class="row">
        <button disabled={busy || !len} on:click={() => seek(0)}>最初へ</button>
        <button disabled={busy || !len} on:click={() => seek(len - 1)}>1手戻す</button>
        <button disabled={busy || len === longest.actions.length} on:click={() => seek(len + 1)}>
          やり直す
        </button>
      </div>
      <small class="muted num" role="status">
        {busy ? '計算中…' : '検討 ' + len + ' / ' + variationLimit + '手'}
      </small>
    </div>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    {#if view.finished}
      <h2>
        {view.team ? (view.rank[0] % 2 ? 'B組' : 'A組') : room.players[view.rank[0]].name}の勝ち
      </h2>
    {:else if end}
      <p>検討の上限に達しました。続きをbotと指すか、前の手順に戻れます。</p>
    {:else}
      <div class="spread">
        <h2>{room.players[hand].name}の手札</h2>
        {#if !ready}
          <small class="muted">1手試すと、本譜と見比べられます。</small>
        {:else}
          <small class="muted">検討中の手は戦績に残りません。</small>
        {/if}
      </div>
      {#key hand}
        <Hand room={sample} busy={frozen} {send} localHints={async () => pos.candidates} />
      {/key}
    {/if}
    {#if ready}
      <details class="other">
        <summary>手札と山札を見る</summary>
        {#each [...view.hands, pos.deck] as cards, i}
          <div>
            <small>{room.players[i]?.name || '山札'}　{cards.length}枚</small>
            <div class="cards">
              {#each cards as card}<Card {card} size={36} />{/each}
            </div>
          </div>
        {/each}
      </details>
    {:else}
      <button class="link" disabled={busy} on:click={() => (ready = true)}>
        本譜と候補を表示
      </button>
    {/if}
    <svelte:fragment slot="side">
      {#if ready}
        <section class="panel stack">
          <div class="spread">
            <h2>推定勝率</h2>
            <select bind:value={focus} aria-label="比較する席">
              {#each room.players as p, i}
                <option value={i}>{p.name}</option>
              {/each}
            </select>
          </div>
          <div class="metrics num">
            <div><small>分岐前</small><b>{initial.pos.winRates[focus].toFixed(1)}%</b></div>
            <div><small>検討の{len}手後</small><b class="accent">{rate.toFixed(1)}%</b></div>
            <div>
              <small>本譜の{len}手後</small><b>
                {actual[start + len] ? actual[start + len][focus].toFixed(1) + '%' : '―'}
              </b>
            </div>
          </div>
          {#if len}
            <small>分岐前から {shift(initial.pos.winRates[focus], rate)}ポイント</small>
          {/if}
          <small class="muted">{pos.estimate}ドローやパスも1手です。</small>
        </section>
        {#if written}
          <section class="comparison">
            <h3>最初の1手</h3>
            <div class="pair">
              {#each [written, tried[0]] as move, i}
                <div>
                  <small class="muted">
                    {i === 0 ? '本譜' : '検討'}{move ? ' ・ ' + room.players[move.seat].name : ''}
                  </small>
                  {#if move}
                    {#if move.action.type === 'play'}<Played
                        action={move.action}
                        {base}
                        {classic}
                        size={28}
                      />{/if}
                    <div class="scroll num">{move.text}</div>
                    <small class:error={move.penalty}>{eventLabel(move)}</small>
                  {:else}
                    <p class="muted">手を選んでください。</p>
                  {/if}
                </div>
              {/each}
            </div>
            {#if tried[0]}
              <small class="muted">
                {tried[0].seat === written.seat && tried[0].text === written.text
                  ? '本譜と同じ手です。'
                  : '本譜とは異なる手を選びました。'}
              </small>
            {/if}
          </section>
        {/if}
        <div class="row">
          <button
            disabled={busy || !len || stored || snapshots.length >= buttons.length}
            on:click={stash}
          >
            {stored ? '手順を控えました' : '手順を控える'}
          </button>
          {#if len}<button class="link" disabled={busy} on:click={exportLine}>
              手順を保存
            </button>{/if}
        </div>
        {#if $notes.data}
          <LineMarks
            id={room.id}
            index={start}
            note={saved}
            line={current.actions}
            disabled={frozen}
            restore={(line) => step(line)}
          />
        {:else if $notes.error}
          <small class="error">{$notes.error}</small>
        {/if}
        {#if snapshots.length}
          <section class="stack lines">
            <h3>控えた手順</h3>
            {#each snapshots as item, i}
              <div class="row">
                <button class="line" disabled={busy} on:click={() => restore(item)}>
                  <span class="accent">{buttons[i]}</span>
                  <span class="scroll num">
                    {item.pos.view.log
                      .slice(start)
                      .map((m) => m.text)
                      .join('　')}
                  </span>
                  <span class="num">{item.pos.winRates[focus].toFixed(1)}%</span>
                </button>
                <button
                  class="link"
                  aria-label={'手順' + buttons[i] + 'を外す'}
                  on:click={() => (snapshots = snapshots.filter((s) => s !== item))}
                >
                  外す
                </button>
              </div>
            {/each}
            <small class="muted">控えは本譜に戻るまで、この画面で4件まで比較できます。</small>
          </section>
        {/if}
        {#if longest.actions.length}
          <section>
            <h3>検討手順</h3>
            {#if tried.length}
              <PracticeMove
                move={tried.at(-1)}
                settings={room.config.settings}
                reverse={tried.at(-2)?.revolution ?? position.view.revolution}
                title="検討した直前の手で練習"
                newTab
              />
            {/if}
            <div class="sequence">
              {#each longest.pos.view.log.slice(start) as move, i}
                <button
                  class:active={len === i + 1}
                  disabled={busy}
                  aria-current={len === i + 1 ? 'step' : undefined}
                  on:click={() => seek(i + 1)}
                >
                  <span class="num muted">{i + 1}</span>
                  <b>{room.players[move.seat].name}</b>
                  <span class="scroll num" class:error={move.penalty}>{move.text}</span>
                  <small class="num">{longest.rates[i + 1][focus].toFixed(1)}%</small>
                </button>
              {/each}
            </div>
          </section>
        {/if}
        {#if !view.finished}
          <details>
            <summary>ここからbotと指し直す</summary>
            <div class="stack practice">
              <label class="field">
                自分の席
                <select bind:value={seat}>
                  <option value={-1}>手番の人（{room.players[hand].name}）</option>
                  {#each available as i}
                    {#if i !== hand}<option value={i}>{room.players[i].name}</option>{/if}
                  {/each}
                </select>
              </label>
              <label class="field">
                相手の強さ
                <select bind:value={level}>
                  {#each levels.slice(1) as name, i}<option value={i + 1}>{name}</option>{/each}
                </select>
              </label>
              <button class="primary" disabled={frozen} on:click={practice}>練習を始める</button>
            </div>
          </details>
        {/if}
      {:else}
        <section class="panel stack">
          <h2>次の1手</h2>
          <p>本譜の手を伏せています。手番の人の立場で考えてください。</p>
          {#each view.hands as cards, i}
            {@const shown = position.visibleSeats?.includes(i)
              ? cards
              : position.visibleHands?.[i]?.filter((c) => c !== '?')}
            {#if i !== hand && shown?.length}
              <small>{room.players[i].name}の公開手札</small>
              <div class="cards">
                {#each shown as card}<Card {card} size={36} />{/each}
              </div>
            {/if}
          {/each}
        </section>
      {/if}
    </svelte:fragment>
  </Surface>
</div>

<style>
  h1 {
    scroll-margin-top: 16px;
  }
  .panel {
    padding: 16px;
    gap: 8px;
  }
  .panel select {
    max-width: 100%;
    width: auto;
    font-size: var(--sm);
  }
  .cards {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin-top: 4px;
  }
  .other > div,
  .practice {
    margin-top: 12px;
  }
  .metrics {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 8px;
  }
  .metrics small {
    display: block;
    color: var(--muted);
    font-size: var(--xs);
  }
  .metrics b {
    font-size: var(--lg);
  }
  .comparison {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 8px;
  }
  .pair {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 8px;
  }
  .pair .num {
    font-size: var(--sm);
    margin-top: 4px;
  }
  .lines {
    gap: 8px;
  }
  .line {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    flex: 1;
    font-size: var(--sm);
    text-align: left;
    padding: 8px;
  }
  .sequence {
    margin-top: 8px;
    max-height: 300px;
    overflow: auto;
  }
  .sequence button {
    display: grid;
    grid-template-columns: 24px minmax(60px, 1fr) minmax(0, 1.5fr) auto;
    font-size: var(--sm);
    font-weight: 400;
    gap: 8px;
    width: 100%;
    text-align: left;
    padding: 8px;
    border: 0;
    border-radius: 0;
    border-bottom: 2px solid var(--line);
  }
  .sequence button.active {
    background: var(--surface);
    border-color: var(--accent);
  }
  .sequence button:focus-visible {
    outline-offset: -2px;
  }
  @media (max-width: 767px) {
    .spread .row button {
      padding: 8px;
    }
  }
</style>
