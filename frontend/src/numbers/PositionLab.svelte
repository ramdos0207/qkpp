<script lang="ts">
  import { onMount } from 'svelte'
  import { ArrowLeft, ArrowRight, BookmarkPlus } from 'lucide-svelte'
  import { numberInfo, toast } from '../app'
  import Card from '../Card.svelte'
  import Hand from '../play/Hand.svelte'
  import Stage from '../play/Stage.svelte'
  import RuleDetails from '../play/RuleDetails.svelte'
  import Played from '../play/Played.svelte'
  import { levels, type Position, type Send } from '../play/api'
  import { eventLabel } from '../play/draft'
  import { presets, type Review } from '../rules/types'
  import {
    PositionLab,
    label,
    line,
    splitPoint,
    snapshot,
    activeRoom,
    type Line,
  } from './position-lab'
  import { zoneName } from './position'

  export let setup: Position
  export let initialLevel: number
  export let close: () => void
  export let save: (value: Position, index: number) => void

  type Variation = { name: string; end: Line }
  const active = new PositionLab()
  const panels = ['手札と山札', '候補手', '手順', '比較'] as const
  let panel: (typeof panels)[number] = '手札と山札'
  let current: Review | undefined
  let end: Line | undefined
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
  let slot = 0
  const { settings } = setup
  const classic = settings.preset === 'classic'
  $: room = current ? activeRoom(current.view, setup) : null
  $: cursor = current?.view.log.length ?? 0
  $: maximum = end?.log.length ?? 0
  $: if (!busy) slot = cursor
  $: last = current?.view.log.at(-1)

  onMount(() => {
    heading.focus()
    void change(() => active.start(setup))
    return () => {
      stopped = true
      active.close()
    }
  })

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
      if (resync && current) {
        await active.start(setup)
        await active.follow([], current.view.log, (n) => (progress = n + '手を復元中…'))
      }
      resync = false
      await run()
      if (stopped) return false
      const updated = await active.ask<Review>('analyze')
      const previous = end
      const newLine = line(updated)
      if (restored) {
        end = restored
      } else if (previous && splitPoint(newLine.log, previous.log) < previous.log.length) {
        store(previous)
        end = newLine
      } else end = newLine
      current = updated
      return true
    } catch (e) {
      // Recover the last confirmed position before the next operation even
      // if only part of a long replay completed when the worker timed out.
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
      <span class="tag">{presets[settings.preset]}</span>
    </div>
    <button on:click={close}><ArrowLeft size={16} />編集に戻る</button>
  </div>
  <p class="muted">この端末で各席の手を試せます。対局や図鑑には記録されません。</p>
  <RuleDetails {settings} />
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if busy}<small role="status">{progress || '局面を計算しています…'}</small>{/if}
  {#if current && room && end}
    {@const view = current.view}
    <div class="columns">
      <div class="stack">
        <Stage {view} config={room.config} players={room.players} inspect={numberInfo} />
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
        </div>
        {#if !view.finished}
          <div class="spread">
            <h3>{zoneName(view.turn)}の手札</h3>
            <div class="row">
              <select aria-label="botの強さ" bind:value={level} disabled={busy}>
                {#each levels.slice(1) as title, i}<option value={i + 1}>{title}</option>{/each}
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
            <span class="number">{label(last)}</span>
            {#if last.action.type === 'play'}<small>{eventLabel(last)}</small>{/if}
          </div>
        {/if}
      </div>

      <aside class="stack">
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
          {#if !classic}
            <section>
              <h3>山札　{current.deck.length}枚</h3>
              {#if current.deck.length}
                <small class="muted">
                  左から引く順です。{settings.refill === 'shuffle'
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
                  <Played action={candidate.action} {classic} base={settings.base} />
                  <small>{candidate.reason}</small>
                </section>
              {:else}<p class="muted">
                  候補が見つかりませんでした。手札から試してください。
                </p>{/each}
            {/key}
          {/if}
        {:else if panel === '手順'}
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
                <span class="number">{label(move)}</span>
                {#if move.action.type === 'play' && eventLabel(move)}<small
                    class:error={move.penalty}
                  >
                    {eventLabel(move)}
                  </small>{/if}
              </button>
            {/each}
          </div>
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
              {#if different}
                <span class="number">
                  {first + 1}手目　{zoneName(different.seat)}　{label(different)}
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
                <button disabled={busy} on:click={() => seek(branch.end.log.length, branch.end)}>
                  再現する
                </button>
                {#if different && first !== cursor}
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
      </aside>
    </div>
  {/if}
</div>

<style>
  .columns {
    display: grid;
    grid-template-columns: minmax(0, 3fr) minmax(0, 2fr);
    gap: 32px;
  }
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
  @media (max-width: 767px) {
    .columns {
      grid-template-columns: minmax(0, 1fr);
      gap: 24px;
    }
  }
</style>
