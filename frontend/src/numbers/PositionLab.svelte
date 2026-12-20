<script lang="ts">
  import { onMount } from 'svelte'
  import { ArrowLeft, ArrowRight, BookmarkPlus } from 'lucide-svelte'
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
    storedPlan,
    activeRoom,
    type Line,
    type Plan,
  } from './position-lab'
  import { cardsOnly } from '../play/mode'
  import { zoneName, type Recording } from './position'
  import PositionExample from './PositionExample.svelte'
  import PositionSuite from './PositionSuite.svelte'
  import PracticeMove from './PracticeMove.svelte'
  import PositionSearch from './PositionSearch.svelte'

  export let setup: Position
  export let initialLevel: number
  export let plan: Plan | undefined
  export let backToSheet = ''
  export let saveRecording: (record: Recording, name: string) => void
  export let intended: string
  export let close: () => void
  export let save: (value: Position, index: number) => void

  type Variation = { name: string; end: Line }
  const active = new PositionLab()
  const panels = ['手札と山札', '候補手', '手順', '比較'] as const
  let panel: (typeof panels)[number] = '手札と山札'
  let current: Review | undefined
  let end: Line | undefined
  let original: Line | undefined
  let branches: Variation[] = []
  let name = ''
  let level = initialLevel
  let count = 5
  let heading: HTMLElement
  let busy = false
  let stopped = false
  let resync = false
  let progress = ''
  let error = ''
  let banner = ''
  let serial = 1
  let pendingSave = false
  let recordName = ''
  let recordError = ''
  let recordOpen = false
  let toHere = false
  let slot = 0
  const { settings } = setup
  const symbolsOnly = cardsOnly(settings)
  const winning = Array.from(
    new Map(plan?.winning.map((a) => [puzzleNotation(a, symbolsOnly), a] as const)).entries(),
  )
  $: room = current ? activeRoom(current.view, setup) : null
  $: cursor = current?.view.log.length ?? 0
  $: maximum = end?.log.length ?? 0
  $: if (!busy) slot = cursor
  $: last = current?.view.log.at(-1)
  $: upcoming = end?.log[cursor]
  $: if (!cursor) toHere = false
  $: snippet = excerpt((toHere ? current?.view.log : end?.log) || [], symbolsOnly)
  $: extended = intended + (intended ? '\n' : '') + snippet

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
    let alternative: Line | undefined
    const ok = await change(async () => {
      await active.start(setup)
      if (plan?.alternative?.length) {
        const other = storedPlan({ log: plan.alternative, cursor: 0 })
        alternative = await active.replay(
          other,
          (n) => (progress = '自分の手から' + n + '手を再現中…'),
        )
      }
      if (plan) {
        const size = plan.line.length
        checked = await active.replay(plan, (n) => (progress = n + ' / ' + size + '手を再現中…'))
      }
    })
    if (ok && checked) {
      original = end = checked
      if (alternative) store(alternative, '自分の手からの応手')
      const title =
        plan?.origin === 'study'
          ? '最善手順'
          : plan?.origin === 'sheet'
            ? '数譜の手順'
            : plan?.origin === 'compared'
              ? '照合した手順'
              : plan?.saved
                ? '保存した手順'
                : '検証手順'
      store(checked, title)
      panel = alternative ? '比較' : '手順'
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
    </div>
    <div class="row">
      {#if backToSheet}<a href={'#' + backToSheet}>元の数譜に戻る</a>{/if}
      <button on:click={close}><ArrowLeft size={16} />編集に戻る</button>
    </div>
  </div>
  {#if plan?.origin === 'study' && plan.saved}
    <p>
      復習で選んだ{plan.saved.cursor +
        1}手目の直前から、最善手順や別の手を試せます。ここでの着手は問題レートや解答履歴に影響しません。
    </p>
  {:else if plan?.origin === 'sheet'}
    <p class="muted">
      数譜と照合できた手順を再現しました。山札は検討用の配置です。ここでの着手は元の対局や図鑑に記録されません。
    </p>
  {:else}
    <p class="muted">サーバーで各席の手を試せます。対局や図鑑には記録されません。</p>
  {/if}
  <RuleDetails {settings} />
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if busy}<small role="status">{progress || '局面を計算しています…'}</small>{/if}
  {#if current && room && end}
    {@const view = current.view}
    <Surface {room} {busy} {send} showNames wide inspect={numberInfo}>
      <div class="spread">
        <div class="row">
          <button disabled={busy || !cursor} on:click={() => seek(cursor - 1)}>
            <ArrowLeft size={16} />1手戻す
          </button>
          <strong class="num">{cursor} / {maximum}手</strong>
          <button disabled={busy || cursor === maximum} on:click={() => seek(cursor + 1)}>
            1手進む<ArrowRight size={16} />
          </button>
        </div>
        <button class="link" disabled={busy || !cursor} on:click={() => seek(0)}>
          最初に戻す
        </button>
        {#if (plan?.origin === 'study' || plan?.origin === 'sheet') && plan.saved && original && (cursor !== plan.saved.cursor || original !== end)}
          <button
            class="link"
            disabled={busy}
            on:click={() => seek(plan?.saved?.cursor ?? 0, original)}
          >
            {plan.origin === 'sheet' ? '数譜で選んだ局面へ' : '復習した手の直前へ'}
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
            <button disabled={busy} on:click={() => send('auto', { level, count: 1 })}>
              botで1手
            </button>
          </div>
        </div>
        {#key current}
          <Hand {room} {busy} {send} localHints={async () => current?.candidates || []} />
        {/key}
        <details>
          <summary>botで数手進める</summary>
          <div class="row inset">
            <select aria-label="自動で進める手数" disabled={busy} bind:value={count}>
              {#each [2, 3, 5, 10, 20] as n}<option value={n}>{n}手</option>{/each}
            </select>
            <button disabled={busy} on:click={() => send('auto', { level, count })}>
              botで{count}手
            </button>
          </div>
        </details>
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
          <PracticeMove
            move={last}
            {settings}
            reverse={cursor > 1 ? end.log[cursor - 2].revolution : setup.revolution}
            newTab
          />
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
      <svelte:fragment slot="side">
        <nav class="tabs" aria-label="検討の表示">
          {#each panels as item}
            <button
              class:active={panel === item}
              aria-pressed={panel === item}
              on:click={() => (panel = item)}
            >
              {item}{item === '比較' && branches.length ? ' ' + branches.length : ''}
            </button>
          {/each}
        </nav>
        {#if banner}<small role="status">{banner}</small>{/if}
        {#if panel === '手札と山札'}
          {#each view.hands as cards, seat}
            <section>
              <div class="spread">
                <h3 class:accent={!view.finished && view.turn === seat}>
                  {zoneName(seat)}　{cards.length}枚
                </h3>
                <small class="number">
                  {view.team ? 'チーム' : ''}勝率の目安　{current.winRates[seat].toFixed(1)}%
                </small>
              </div>
              {#if cards.length}
                <div class="row pile">
                  {#each cards as card}<Card {card} size={36} />{/each}
                </div>
              {/if}
            </section>
          {/each}
          {#if current.estimate}<small class="muted">{current.estimate}</small>{/if}
          {#if current.deck.length || hasRule(settings, 'draw')}
            <section>
              <h3>山札　{current.deck.length}枚</h3>
              {#if current.deck.length}
                <small class="muted">
                  左から引く順です。{hasRule(settings, 'refill') && settings.refill === 'shuffle'
                    ? '補充時に捨て札の順が変わります。'
                    : ''}
                </small>
                <div class="row pile">
                  {#each current.deck as card}<Card {card} size={36} />{/each}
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
                save={end.log.length
                  ? () => end && saveRecording({ log: end.log, cursor }, recordName.trim())
                  : undefined}
              />
            {/key}
            <p>第{view.turn + 1}席のbotが見える札から考えた候補です。</p>
            {#key current}
              {#each current.candidates as candidate}
                <section class="stack candidate">
                  <div class="spread">
                    <strong class="number">{candidate.text}</strong>
                    <button
                      disabled={busy}
                      on:click={() => send('action', { index: cursor, action: candidate.action })}
                    >
                      この手を試す
                    </button>
                  </div>
                  <Played action={candidate.action} classic={symbolsOnly} base={settings.base} />
                  <small>{candidate.reason}</small>
                </section>
              {:else}<p class="muted">
                  候補が見つかりませんでした。手札から試してください。
                </p>{/each}
            {/key}
          {/if}
        {:else if panel === '手順'}
          {#if !cursor && winning.length > 1}
            <details>
              <summary>勝てる初手を試す（{winning.length}手）</summary>
              <p class="muted">選んだ1手だけを指します。元の検証手順は「比較」に残ります。</p>
              <div class="row inset">
                {#each winning as [text, action]}
                  <button disabled={busy} on:click={() => send('action', { index: 0, action })}>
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
              on:change={() => seek(slot)}
            />
          </label>
          <div class="log">
            <button disabled={busy} class:here={!cursor} on:click={() => seek(0)}>初期局面</button>
            {#each end.log as move, i}
              <button disabled={busy} class:here={cursor === i + 1} on:click={() => seek(i + 1)}>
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
            {#key end.log}
              <HandFlow
                {busy}
                local={{
                  log: end.log,
                  remaining: end.hands,
                  names: setup.hands.map((_, i) => zoneName(i)),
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
                log={end.log}
                save={() => end && saveRecording({ log: end.log, cursor }, recordName.trim())}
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
                <button disabled={busy} on:click={keepLine}>この手順を別の下書きに保存</button>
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
                <small>
                  この手順を想定手順・解説の末尾に足します。公開すると解答後に読めます。
                </small>
                {#if intended.includes(snippet)}
                  <small role="status">この手順は解説に含まれています。</small>
                {:else if extended.length > 1000}
                  <small class="error">
                    解説の上限を{extended.length - 1000}文字超えます。手順を短くしてください。
                  </small>
                {:else}
                  <button disabled={busy} on:click={append}>
                    解説に追記（計{extended.length}文字）
                  </button>
                {/if}
              </div>
            </details>
          {/if}
        {:else}
          <p>戻って別の手を指すと、元の手順をここに残します。編集に戻るまで12件を比較できます。</p>
          <form class="row" on:submit|preventDefault={keep}>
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
            {@const first = splitPoint(current.view.log, branch.end.log)}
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
                {#each branch.end.hands as n, i}
                  <small class="number">
                    {zoneName(i)}　{n}枚　{branch.end.winRates[i].toFixed(1)}%
                  </small>
                {/each}
              </div>
              <div class="row">
                {#if different}
                  <button disabled={busy} on:click={() => seek(first + 1, branch.end)}>
                    {first + 1}手目を試す
                  </button>
                {/if}
                <button disabled={busy} on:click={() => seek(branch.end.log.length, branch.end)}>
                  再現する
                </button>
                {#if first !== cursor}
                  <button class="link" disabled={busy} on:click={() => seek(first)}>
                    分岐点へ
                  </button>
                {/if}
                <button
                  class="link"
                  disabled={busy}
                  on:click={() => (branches = branches.filter((b) => b !== branch))}
                >
                  外す
                </button>
              </div>
            </section>
          {/each}
          {#if branches.length}<small class="muted">{current.estimate}</small>{/if}
        {/if}
        <hr />
        <div class="row">
          {#if panel !== '比較'}
            <button on:click={keep} disabled={busy}><BookmarkPlus size={16} />比較に残す</button>
          {/if}
          {#if !view.finished && !view.rank.length}
            <button
              class="link"
              aria-expanded={pendingSave}
              disabled={busy}
              on:click={() => (pendingSave = !pendingSave)}
            >
              配置を下書きに保存
            </button>
          {/if}
        </div>
        {#if pendingSave}
          <p>
            現在の手札・山札・場・手番・革命とルールを保存します。補充予定の札は山札の末尾に置き、ドロー済み・パス済み・追加操作の状態は引き継ぎません。
          </p>
          <div><button on:click={savePosition} disabled={busy}>別の下書きに保存</button></div>
        {/if}
      </svelte:fragment>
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
