<script lang="ts">
  import { onMount, untrack } from 'svelte'
  import { ArrowLeft, ArrowRight, BookmarkPlus } from '@lucide/svelte'
  import { numberInfo, toast } from '../app'
  import Card from '../Card.svelte'
  import Hand from '../play/Hand.svelte'
  import HandFlow from '../play/HandFlow.svelte'
  import Surface from '../play/Surface.svelte'
  import RuleDetails from '../play/RuleDetails.svelte'
  import Played from '../play/Played.svelte'
  import { botLevels, type Position, type Send } from '../play/api'
  import { eventLabel } from '../play/draft'
  import { hasRule, presetLabel, type Review } from '../rules/types'
  import { puzzleNotation } from './learn'
  import {
    PositionLab,
    excerpt,
    label,
    line,
    splitPoint,
    snapshot,
    activeRoom,
    type Line,
    type Plan,
  } from './position-lab'
  import { cardsOnly } from '../play/mode'
  import { zoneName, noCpuTurnLabel, type PuzzlePosition, type Recording } from './position'
  import PositionExample from './PositionExample.svelte'
  import PositionSuite from './PositionSuite.svelte'
  import PositionSearch from './PositionSearch.svelte'

  interface Props {
    setup: PuzzlePosition
    initialLevel: number
    plan: Plan | undefined
    backToSheet?: string
    saveRecording: (record: Recording, name: string) => void
    intended: string
    close: () => void
    save: (value: Position, index: number) => void
  }

  let {
    setup,
    initialLevel,
    plan,
    backToSheet = '',
    saveRecording,
    intended = $bindable(),
    close,
    save,
  }: Props = $props()

  type Variation = { name: string; end: Line }
  const active = new PositionLab()
  const panels = ['手札と山札', '候補手', '手順', '比較'] as const
  let panel: (typeof panels)[number] = $state('手札と山札')
  let current = $state.raw<Review>()
  let end = $state.raw<Line>()
  let original = $state.raw<Line>()
  let branches = $state.raw<Variation[]>([])
  let name = $state('')
  let level = $state(untrack(() => initialLevel))
  let count = $state(5)
  let heading = $state<HTMLElement>()!
  let busy = $state(false)
  let stopped = false
  let resync = false
  let progress = $state('')
  let error = $state('')
  let banner = $state('')
  let serial = 1
  let pendingSave = $state(false)
  let recordName = $state('')
  let recordError = $state('')
  let recordOpen = $state(false)
  let toHere = $state(false)
  let slot = $state(0)
  const settings = $derived(setup.settings)
  const handSeats = $derived(setup.noCpuTurn ? [0] : [...setup.hands.keys()])
  const symbolsOnly = $derived(cardsOnly(settings))
  const winning = $derived(
    Array.from(
      new Map(plan?.winning.map((a) => [puzzleNotation(a, symbolsOnly), a] as const)).entries(),
    ),
  )
  const room = $derived(current ? activeRoom(current.view, setup) : null)
  const cursor = $derived(current?.view.log.length ?? 0)
  const maximum = $derived(end?.log.length ?? 0)
  $effect(() => {
    if (!busy) slot = cursor
  })
  const last = $derived(current?.view.log.at(-1))
  const upcoming = $derived(end?.log[cursor])
  $effect(() => {
    if (!cursor) toHere = false
  })
  const snippet = $derived(excerpt((toHere ? current?.view.log : end?.log) || [], symbolsOnly))
  const extended = $derived(intended + (intended ? '\n' : '') + snippet)

  onMount(() => {
    heading.focus()
    void start()
    return () => {
      stopped = true
      active.close()
    }
  })
  async function start() {
    let checked: Line | undefined
    const ok = await change(async () => {
      await active.start(setup)
      if (plan) {
        const size = plan.line.length
        checked = await active.replay(plan, (n) => (progress = n + ' / ' + size + '手を再現中…'))
      }
    })
    if (ok && checked) {
      original = end = checked
      const title =
        plan?.origin === 'sheet'
          ? '数譜の手順'
          : plan?.origin === 'compared'
            ? '照合した手順'
            : plan?.saved
              ? '保存した手順'
              : '検証手順'
      store(checked, title)
      panel = '手順'
    }
  }

  function append() {
    if (!snippet || extended.length > 1000 || intended.includes(snippet)) return
    intended = extended
    toast('編集中の解説に追記しました。編集に戻って下書きを保存できます。')
  }

  function keepLine() {
    if (!end?.log.length || busy) return
    recordError = ''
    try {
      saveRecording({ log: end.log, cursor }, recordName.trim())
      toast('手順と再生位置を別の下書きに保存しました。')
      recordName = ''
      recordOpen = false
    } catch (e) {
      recordError = (e as Error).message
    }
  }

  // Retain the future when stepping backwards. Only after a different move
  // succeeds do we split off the old line and put it on the comparison list.
  function store(end: Line, title = '') {
    const others = branches.filter((b) => !sameLine(b.end, end))
    branches = [{ name: title || '手順' + serial++, end }, ...others].slice(0, 12)
    banner = branches[0].name + 'を比較に残しました。'
  }
  function sameLine(a: Line, b: Line) {
    return a.log.length === b.log.length && splitPoint(a.log, b.log) === a.log.length
  }
  function keep() {
    if (!current) return
    store(line(current), name.trim())
    name = ''
    panel = '比較'
  }
  async function change(run: () => Promise<unknown>, restored?: Line): Promise<boolean> {
    if (busy || stopped) return false
    busy = true
    error = banner = progress = ''
    pendingSave = false
    try {
      if ((resync || active.lost) && current) {
        await active.start(setup)
        await active.follow([], current.view.log, (n) => (progress = n + '手を復元中…'))
      }
      resync = false
      await run()
      if (stopped) return false
      const updated = await active.ask<Review>('analyze')
      const previous = end
      const newLine = line(updated)
      const shared = previous ? splitPoint(newLine.log, previous.log) : 0
      if (restored) {
        end = restored
      } else if (previous && shared < previous.log.length) {
        // Replaying the next step by hand keeps the rest of the line.
        if (shared === newLine.log.length) end = previous
        else {
          if (!branches.some((b) => sameLine(previous, b.end))) store(previous)
          end = newLine
        }
      } else end = newLine
      current = updated
      return true
    } catch (e) {
      // Recover the last confirmed position before the next operation even
      // if only part of a long replay completed before a disconnect.
      resync = true
      error = (e as Error).message
      return false
    } finally {
      busy = false
      progress = ''
    }
  }
  const send: Send = (op, data) => change(() => active.ask(op, data))
  async function seek(to: number, target = end) {
    if (!current || !target || busy || to < 0 || to > target.log.length) return
    const old = end
    const before = current.view.log
    const ok = await change(
      () =>
        active.follow(
          before,
          target.log.slice(0, to),
          (n) => (progress = n + ' / ' + to + '手を復元中…'),
        ),
      target,
    )
    if (
      ok &&
      old &&
      old !== target &&
      !sameLine(old, target) &&
      !branches.some((b) => sameLine(old, b.end))
    )
      store(old)
  }
  function savePosition() {
    if (!current || busy) return
    try {
      save(snapshot(setup, current), cursor)
      toast('現在の配置を新しい下書きに保存しました。')
      pendingSave = false
    } catch (e) {
      error = (e as Error).message
    }
  }
</script>

<div class="stack">
  <div class="spread">
    <div class="row">
      <h2 tabindex="-1" bind:this={heading}>局面の検討</h2>
      <span class="tag">{presetLabel(settings)}</span>
      {#if setup.noCpuTurn}<strong>{noCpuTurnLabel}</strong>{/if}
    </div>
    <div class="row">
      {#if backToSheet}<a href={'#' + backToSheet}>元の数譜に戻る</a>{/if}
      <button onclick={close}><ArrowLeft size={16} />編集に戻る</button>
    </div>
  </div>
  {#if plan?.origin === 'sheet'}
    <p class="muted">
      数譜と照合できた手順を再現しました。山札は検討用の配置です。ここでの着手は元の対局や図鑑に記録されません。
    </p>
  {:else}
    <p class="muted">対局や図鑑には記録されません。</p>
  {/if}
  <RuleDetails {settings} />
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if busy}<small role="status">{progress || '局面を計算しています…'}</small>{/if}
  {#if current && room && end}
    {@const review = current}
    {@const line = end}
    {@const view = current.view}
    <Surface
      {room}
      {busy}
      {send}
      showNames
      wide
      inspect={numberInfo}
      singlePlayer={setup.noCpuTurn}
    >
      <div class="spread">
        <div class="row">
          <button disabled={busy || !cursor} onclick={() => seek(cursor - 1)}>
            <ArrowLeft size={16} />1手戻す
          </button>
          <strong class="num">{cursor} / {maximum}手</strong>
          <button disabled={busy || cursor === maximum} onclick={() => seek(cursor + 1)}>
            1手進む<ArrowRight size={16} />
          </button>
        </div>
        <button class="link" disabled={busy || !cursor} onclick={() => seek(0)}>
          最初に戻す
        </button>
        {#if plan?.origin === 'sheet' && plan.saved && original && (cursor !== plan.saved.cursor || original !== end)}
          <button
            class="link"
            disabled={busy}
            onclick={() => seek(plan?.saved?.cursor ?? 0, original)}
          >
            数譜で選んだ局面へ
          </button>
        {/if}
      </div>
      {#if upcoming}
        <small>
          次の手　{zoneName(upcoming.seat)}　<span class="number">
            {label(upcoming, symbolsOnly)}
          </span>
        </small>
      {/if}
      {#if !view.finished}
        <div class="spread">
          <h3>{zoneName(view.turn)}の手札</h3>
          <div class="row">
            <select aria-label="botの強さ" bind:value={level} disabled={busy}>
              {#each botLevels(settings) as title, i}<option value={i + 1}>{title}</option>{/each}
            </select>
            <button disabled={busy} onclick={() => send('auto', { level, count: 1 })}>
              botで1手
            </button>
          </div>
        </div>
        {#key current}
          <Hand {room} {busy} {send} localHints={async () => current?.candidates || []} />
        {/key}
        <div class="row">
          <select aria-label="自動で進める手数" disabled={busy} bind:value={count}>
            {#each [2, 3, 5, 10, 20] as n}<option value={n}>{n}手</option>{/each}
          </select>
          <button disabled={busy} onclick={() => send('auto', { level, count })}>
            botで{count}手
          </button>
        </div>
      {:else}
        <div class="row">
          <h3>順位</h3>
          {#each view.rank as seat, i}<span>{i + 1}位　{zoneName(seat)}</span>{/each}
        </div>
      {/if}
      {#if last}
        <div class="row">
          <strong>{cursor}手目　{zoneName(last.seat)}</strong>
          <span class="number">{label(last, symbolsOnly)}</span>
          {#if last.action.type === 'play'}<small>{eventLabel(last)}</small>{/if}
        </div>
        {#if last.action.type === 'play'}
          {#key current}
            <PositionExample
              {setup}
              log={end.log}
              at={cursor - 1}
              {busy}
              save={() => end && saveRecording({ log: end.log, cursor }, recordName.trim())}
            />
          {/key}
        {/if}
      {/if}
      {#snippet side()}
        <nav class="tabs" aria-label="検討の表示">
          {#each panels as item}
            <button
              class:active={panel === item}
              aria-pressed={panel === item}
              onclick={() => (panel = item)}
            >
              {item}{item === '比較' && branches.length ? ' ' + branches.length : ''}
            </button>
          {/each}
        </nav>
        {#if banner}<small role="status">{banner}</small>{/if}
        {#if panel === '手札と山札'}
          {#each handSeats as seat}
            {@const cards = view.hands[seat]}
            <section>
              <div class="spread">
                <h3 class:accent={!view.finished && view.turn === seat}>
                  {zoneName(seat)}　{cards.length}枚
                </h3>
                {#if !setup.noCpuTurn}
                  <small class="number">
                    勝率の目安　{review.winRates[seat].toFixed(1)}%
                  </small>
                {/if}
              </div>
              {#if cards.length}
                <div class="row pile">
                  {#each cards as card}<Card {card} size={36} />{/each}
                </div>
              {/if}
            </section>
          {/each}
          {#if !setup.noCpuTurn && review.estimate}<small class="muted">
              {review.estimate}
            </small>{/if}
          {#if review.deck.length || hasRule(settings, 'draw')}
            <section>
              <h3>山札　{review.deck.length}枚</h3>
              {#if review.deck.length}
                <small class="muted">
                  左から引く順です。{hasRule(settings, 'refill') && settings.refill === 'shuffle'
                    ? '補充時に捨て札の順が変わります。'
                    : ''}
                </small>
                <div class="row pile">
                  {#each review.deck as card}<Card {card} size={36} />{/each}
                </div>
              {/if}
            </section>
          {/if}
        {:else if panel === '候補手'}
          {#if view.finished}
            <p>終局しました。手を戻すと、その局面での候補が見られます。</p>
          {:else}
            {#key current}
              <PositionSearch
                {setup}
                {view}
                {busy}
                {send}
                save={line.log.length
                  ? () => end && saveRecording({ log: line.log, cursor }, recordName.trim())
                  : undefined}
              />
            {/key}
            <p>第{view.turn + 1}席のbotが見える札から考えた候補です。</p>
            {#key current}
              {#each review.candidates as candidate}
                <section class="stack candidate">
                  <div class="spread">
                    <strong class="number">{candidate.text}</strong>
                    <button
                      disabled={busy}
                      onclick={() => send('action', { index: cursor, action: candidate.action })}
                    >
                      この手を試す
                    </button>
                  </div>
                  <Played action={candidate.action} classic={symbolsOnly} base={settings.base} />
                  <small>{candidate.reason}</small>
                </section>
              {:else}<p class="muted">候補が見つかりませんでした。</p>{/each}
            {/key}
          {/if}
        {:else if panel === '手順'}
          {#if !cursor && winning.length > 1}
            <details>
              <summary>勝てる初手を試す（{winning.length}手）</summary>
              <p class="muted">選んだ1手だけを指します。元の検証手順は「比較」に残ります。</p>
              <div class="row inset">
                {#each winning as [text, action]}
                  <button disabled={busy} onclick={() => send('action', { index: 0, action })}>
                    {text}
                  </button>
                {/each}
              </div>
            </details>
          {/if}
          <label class="stack seek">
            <b>再生位置　{slot}手目</b>
            <input
              type="range"
              aria-label="手順の再生位置"
              min={0}
              max={maximum}
              step={1}
              bind:value={slot}
              disabled={busy || !maximum}
              onchange={() => seek(slot)}
            />
          </label>
          <div class="log">
            <button disabled={busy} class:here={!cursor} onclick={() => seek(0)}>初期局面</button>
            {#each line.log as move, i}
              <button disabled={busy} class:here={cursor === i + 1} onclick={() => seek(i + 1)}>
                <small class="num">{i + 1}　{zoneName(move.seat)}</small>
                <span class="number">{label(move, symbolsOnly)}</span>
                {#if move.action.type === 'play' && eventLabel(move)}<small
                    class:error={move.penalty}
                  >
                    {eventLabel(move)}
                  </small>{/if}
              </button>
            {/each}
          </div>
          {#if maximum}
            {#key line.log}
              <HandFlow
                {busy}
                local={{
                  log: line.log,
                  remaining: line.hands,
                  names: handSeats.map(zoneName),
                  settings,
                  initialRevolution: setup.revolution,
                  firstSeat: setup.turn,
                  jump: (n) => {
                    void seek(n)
                    heading.focus()
                  },
                }}
              />
              <PositionSuite
                {setup}
                {busy}
                log={line.log}
                save={() => end && saveRecording({ log: line.log, cursor }, recordName.trim())}
              />
            {/key}
            <details bind:open={recordOpen}>
              <summary>手順ごと下書きに保存</summary>
              <div class="stack inset">
                <p>
                  初期の配置とルールから{maximum}手目までを保存します。次回は{cursor}手目から検討を続けられます。
                </p>
                <label class="field">
                  下書き名（任意）
                  <input maxlength="60" bind:value={recordName} />
                </label>
                <button disabled={busy} onclick={keepLine}>この手順を別の下書きに保存</button>
                {#if recordError}<small class="error" role="alert">{recordError}</small>{/if}
              </div>
            </details>
            <details>
              <summary>手順を解説に使う</summary>
              <div class="stack inset">
                {#if cursor > 0 && cursor < maximum}
                  <label class="check">
                    <input type="checkbox" bind:checked={toHere} />現在の{cursor}手目まで
                  </label>
                {/if}
                <p class="preview number">{snippet}</p>
                {#if intended.includes(snippet)}
                  <small role="status">この手順は解説に含まれています。</small>
                {:else if extended.length > 1000}
                  <small class="error">
                    解説の上限を{extended.length - 1000}文字超えます。手順を短くしてください。
                  </small>
                {:else}
                  <button disabled={busy} onclick={append}>
                    解説に追記（計{extended.length}文字）
                  </button>
                {/if}
              </div>
            </details>
          {/if}
        {:else}
          <form
            class="row"
            onsubmit={(event) => {
              event.preventDefault()
              keep()
            }}
          >
            <input
              class="title"
              placeholder="手順の名前（任意）"
              aria-label="手順の名前"
              bind:value={name}
              maxlength={40}
            />
            <button disabled={busy}>ここまで残す</button>
          </form>
          {#each branches as branch}
            {@const first = splitPoint(review.view.log, branch.end.log)}
            {@const different = branch.end.log[first]}
            <section class="panel stack">
              <div class="spread">
                <b>{branch.name}</b>
                <small>{branch.end.log.length}手</small>
              </div>
              {#if branch.end.winner !== undefined}
                <strong>{zoneName(branch.end.winner)}が1位</strong>
              {/if}
              {#if different}
                <span class="number">
                  {first + 1}手目　{zoneName(different.seat)}　{label(different, symbolsOnly)}
                </span>
              {:else if first === cursor}<small>現在と同じ局面です。</small>
              {:else}<small>現在の手順の途中です。</small>{/if}
              <div class="row">
                {#each handSeats as i}
                  <small class="number">
                    {zoneName(i)}　{branch.end.hands[i]}枚
                    {#if !setup.noCpuTurn}{branch.end.winRates[i].toFixed(1)}%{/if}
                  </small>
                {/each}
              </div>
              <div class="row">
                {#if different}
                  <button disabled={busy} onclick={() => seek(first + 1, branch.end)}>
                    {first + 1}手目を試す
                  </button>
                {/if}
                <button disabled={busy} onclick={() => seek(branch.end.log.length, branch.end)}>
                  再現する
                </button>
                {#if first !== cursor}
                  <button class="link" disabled={busy} onclick={() => seek(first)}>
                    分岐点へ
                  </button>
                {/if}
                <button
                  class="link"
                  disabled={busy}
                  onclick={() => (branches = branches.filter((b) => b !== branch))}
                >
                  外す
                </button>
              </div>
            </section>
          {/each}
          {#if !setup.noCpuTurn && branches.length}<small class="muted">
              {review.estimate}
            </small>{/if}
        {/if}
        <hr />
        <div class="row">
          {#if panel !== '比較'}
            <button onclick={keep} disabled={busy}><BookmarkPlus size={16} />比較に残す</button>
          {/if}
          {#if !view.finished && !view.rank.length}
            <button
              class="link"
              aria-expanded={pendingSave}
              disabled={busy}
              onclick={() => (pendingSave = !pendingSave)}
            >
              配置を下書きに保存
            </button>
          {/if}
        </div>
        {#if pendingSave}
          <p>
            現在の手札・山札・場・手番・革命とルールを保存します。補充予定の札は山札の末尾に置き、ドロー済み・パス済み・追加操作の状態は引き継ぎません。
          </p>
          <div><button onclick={savePosition} disabled={busy}>別の下書きに保存</button></div>
        {/if}
      {/snippet}
    </Surface>
  {/if}
</div>

<style>
  .candidate {
    gap: 8px;
    padding-bottom: 16px;
    border-bottom: 2px solid var(--line);
  }
  .pile {
    padding-top: 8px;
    gap: 4px;
    max-height: 224px;
    overflow-y: auto;
  }
  .inset {
    padding-top: 12px;
  }
  .preview {
    white-space: pre-wrap;
    max-height: 240px;
    overflow: auto;
  }
  .seek {
    gap: 4px;
  }
  .log {
    max-height: 480px;
    overflow-y: auto;
    display: grid;
    gap: 4px;
    padding: 4px;
  }
  .log button {
    justify-content: flex-start;
    flex-wrap: wrap;
    text-align: left;
  }
  .log .here {
    border-color: var(--accent);
    color: var(--accent);
  }
  .title {
    flex: 1;
    min-width: 128px;
  }
</style>
