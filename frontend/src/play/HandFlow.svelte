<script lang="ts">
  import { features } from '../features'
  import { ChevronLeft, ChevronRight } from 'lucide-svelte'
  import Card from '../Card.svelte'
  import type { Active } from './api'
  import type { MoveRecord, Settings } from '../rules/types'
  import { eventLabel } from './draft'
  import { handFlow, handLine, type Category } from './flow'
  import { replayPath } from './replay'
  import { cardsOnly } from './mode'
  import Played from './Played.svelte'
  import PracticeMove from '../numbers/PracticeMove.svelte'

  // A checked offline line needs no server room, player IDs, or replay URL.
  // Only the counts at the end of the line are needed to draw its history.
  type LocalLine = {
    log: MoveRecord[]
    remaining: number[]
    names: string[]
    settings: Settings
    initialRevolution: boolean
    firstSeat: number
    jump: (index: number) => void
  }
  export let room: Active | undefined = undefined
  export let privateKey = ''
  export let local: LocalLine | undefined = undefined
  export let busy = false
  function fromRoom(active?: Active) {
    if (!active) throw new Error('手札の推移を表示するには対局の手順が必要です。')
    return {
      log: active.view.log,
      names: active.players.map((p) => p.name),
      remaining: active.view.hands.map((h) => h.length),
      settings: active.config.settings,
    }
  }
  const { log, names, remaining, settings } = local ?? fromRoom(room)
  const players = names.map((name) => ({ name }))
  const start = room?.practiceFrom || 0
  const end = log.length
  let open = false
  let seat = local?.firstSeat ?? room?.me ?? room?.view.rank[0] ?? 0
  let category: Category | undefined
  let step = 0
  let position = end
  $: flow = open
    ? handFlow(log, start, seat, remaining[seat], room?.practice ?? true, local?.initialRevolution)
    : undefined
  $: line = flow ? handLine(flow.counts, flow.peak) : ''
  $: selected = flow?.choices.find((choice) => choice.category === category)
  $: x = (1000 * (position - start)) / Math.max(1, end - start)
  $: move = position > start ? log[position - 1] : undefined
  $: now = flow?.counts[position - start]
  $: prior = flow?.counts[position - start - 1]

  function seek(to: number) {
    category = undefined
    position = to
  }
  function choose(key: Category) {
    const bucket = flow?.choices.find((choice) => choice.category === key)
    if (!bucket) return
    step = 0
    category = key
    position = bucket.indices[step]
  }
  function advance(offset: number) {
    if (!selected) return
    step = Math.max(0, Math.min(step + offset, selected.indices.length - 1))
    position = selected.indices[step]
  }
</script>

{#if end > start}
  <details bind:open>
    <summary>手札の推移と行動の内訳</summary>
    {#if flow}
      <div class="stack">
        <div class="spread">
          <select
            value={seat}
            aria-label="手札の推移を見る人"
            on:change={(e) => {
              seat = Number(e.currentTarget.value)
              seek(position)
            }}
          >
            {#each players as p, i}
              <option value={i}>{p.name}{room?.me === i ? '（自分）' : ''}</option>
            {/each}
          </select>
          <strong class="num">出した札 {flow.played}枚</strong>
        </div>
        <div class="row">
          {#each flow.choices as choice}
            <button
              class="count"
              aria-pressed={category === choice.category}
              on:click={() => choose(choice.category)}
            >
              {choice.label}　<b class="num">{choice.indices.length}回</b>
            </button>
          {/each}
        </div>
        {#if flow.biggest || flow.penalty || flow.extra}
          <div class="row">
            {#if flow.biggest}
              <button class="link" on:click={() => seek(flow!.biggestIndex)}>
                最多{flow.biggest}枚を出した手
              </button>
            {/if}
            {#if flow.penalty}
              <span class="num">誤宣言で引いた札 {flow.penalty}枚</span>
            {/if}
            {#if flow.extra}
              <span class="num">追加ドローで引いた札 {flow.extra}枚</span>
            {/if}
          </div>
        {/if}
        {#if line}
          <div class="plot">
            <div class="axis muted num"><span>{flow.peak}枚</span><span>0枚</span></div>
            <div class="chart">
              <svg
                viewBox="0 0 1000 100"
                preserveAspectRatio="none"
                role="img"
                aria-label={players[seat].name + 'の手札枚数の推移'}
              >
                <path d="M0 4H1000 M0 96H1000" stroke="var(--line)" />
                <path d={line} stroke="var(--accent)" />
                <path d={'M' + x + ' 0V100'} stroke-dasharray="4 4" stroke="var(--muted)" />
              </svg>
              <input
                type="range"
                min={start}
                max={end}
                value={position}
                aria-label="手札の推移で手を選ぶ"
                aria-valuetext={(position === start ? '開始時' : position + '手目の後') +
                  ' ' +
                  now +
                  '枚'}
                on:input={(e) => seek(e.currentTarget.valueAsNumber)}
              />
            </div>
          </div>
        {:else}
          <small class="muted">渡し先が記録されていないため、枚数の推移は表示できません。</small>
        {/if}
        {#if selected}
          <div class="row pager">
            <button
              class="icon"
              aria-label="同じ種類の前の手"
              disabled={step <= 0}
              on:click={() => advance(-1)}
            >
              <ChevronLeft size={20} />
            </button>
            <strong class="num">{selected.label}　{step + 1} / {selected.indices.length}</strong>
            <button
              class="icon"
              aria-label="同じ種類の次の手"
              disabled={step + 1 >= selected.indices.length}
              on:click={() => advance(1)}
            >
              <ChevronRight size={20} />
            </button>
          </div>
        {/if}
        <div class="focus">
          <div class="spread" aria-live="polite">
            <b>{position === start ? '開始時' : position + '手目'}</b>
            {#if now !== undefined}
              <span class="num">
                {players[seat].name}　{prior !== undefined && prior !== now
                  ? prior + '枚 → '
                  : ''}<b>{now}枚</b>
              </span>
            {/if}
          </div>
          {#if move}
            <div class="row">
              <span>{players[move.seat].name}</span>
              <span class:error={move.penalty}>{eventLabel(move, players)}</span>
            </div>
            {#if move.action.type === 'play'}
              <Played action={move.action} classic={cardsOnly(settings)} base={settings.base} />
            {:else if move.action.cards?.length || move.drawn.length}
              <div class="cards scroll">
                {#each move.action.cards || move.drawn as card}<Card {card} size={36} />{/each}
              </div>
            {/if}
          {/if}
          {#if features.learn && local}
            <div class="row">
              <button disabled={busy} on:click={() => local?.jump(Math.max(position - 1, start))}>
                {move ? 'この手の直前から検討' : '開始時の局面を検討'}
              </button>
              {#if move}<button disabled={busy} on:click={() => local?.jump(position)}>
                  この手の直後から検討
                </button>{/if}
            </div>
          {:else if room}
            <a href={'#' + replayPath(room.id, Math.max(position - 1, start), false, privateKey)}>
              {move ? 'この手の直前から検討' : '開始時の局面を検討'}
            </a>
          {/if}
          {#if move?.action.type === 'play'}
            <PracticeMove
              {move}
              {settings}
              reverse={log[position - 2]?.revolution ?? local?.initialRevolution ?? false}
              newTab
            />
          {/if}
        </div>
        <small class="muted">
          {#if start}指し直しの開始局面以降を集計。{/if}
          出した札は成功した手の合計で、式の札も含みます。行動を選ぶと該当する手を順に確認できます。
        </small>
      </div>
    {/if}
  </details>
{/if}

<style>
  .stack {
    padding-top: 16px;
    gap: 12px;
    font-size: var(--sm);
  }
  select {
    width: auto;
    max-width: 100%;
  }
  button.count {
    min-height: 36px;
    padding: 4px 8px;
    font-size: var(--sm);
  }
  button[aria-pressed='true'] {
    border-color: var(--accent);
    color: var(--accent);
  }
  .plot {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: 8px;
  }
  .axis {
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    align-items: end;
    font-size: var(--xs);
  }
  .chart {
    position: relative;
    margin-inline: 8px;
  }
  svg {
    display: block;
    width: 100%;
    height: 100px;
    overflow: visible;
  }
  path {
    stroke-width: 2px;
    fill: none;
    vector-effect: non-scaling-stroke;
    stroke-linejoin: round;
  }
  input[type='range'] {
    position: absolute;
    inset: 0 -8px;
    width: calc(100% + 16px);
    height: 100%;
    margin: 0;
    padding: 0;
    opacity: 0;
    cursor: ew-resize;
  }
  .chart:focus-within {
    outline: 2px solid var(--accent);
    outline-offset: 4px;
  }
  .pager {
    justify-content: center;
  }
  .focus {
    display: grid;
    gap: 8px;
    grid-template-columns: minmax(0, 1fr);
    background: var(--surface);
    border-radius: var(--radius);
    padding: 12px 16px;
  }
  .cards {
    display: flex;
    gap: 4px;
  }
</style>
