<script lang="ts">
  import { onMount } from 'svelte'
  import { ArrowLeft } from '@lucide/svelte'
  import { levels } from '../../play/api'
  import { get } from 'svelte/store'
  import { online } from '../../app'
  import { csvCell, saveFile } from '../../browser'
  import { EventTrial } from './event-trial'
  import {
    playSeries,
    summarize,
    type GameResult,
    type SeriesPlan,
    type SeriesState,
  } from './trial-bots'
  import type { Project } from './types'

  interface Props {
    plan: SeriesPlan
    project: Project
    publishedId: string | undefined
    referenceSource: string | undefined
    close: () => void
    current: string
    botBuildId: string
  }

  let { plan, project, publishedId, referenceSource, close, current, botBuildId }: Props = $props()
  const { seats, seed, deals, limit } = $derived(plan)
  const total = $derived(deals * seats.length)
  const labels = $derived(
    seats.map(
      (seat, i) =>
        'bot' +
        (i + 1) +
        ' ' +
        (seat.kind === 'reference' ? '比較用' : current ? '編集中' : '汎用') +
        '・' +
        levels[seat.level],
    ),
  )
  let games: GameResult[] = $state([])
  let moves = $state(0)
  const trial = new EventTrial({ retryBusy: true })
  let heading = $state<HTMLHeadingElement>()!
  let running = $state(true)
  let error = $state('')
  const summary = $derived(summarize(games, seats))

  function stop(message = '') {
    if (!running) return
    trial.close()
    running = false
    error = message
  }

  async function start() {
    try {
      if (!get(online)) throw Error('接続していません。通信が戻ってからお試しください。')
      const first = await trial.start<SeriesState>(
        project,
        referenceSource,
        {
          players: seats.length,
          seed,
          batch: true,
        },
        publishedId,
        { source: current, buildId: botBuildId },
      )
      await playSeries(
        (op, args) => trial.ask<SeriesState>(op, args),
        first,
        plan,
        (progress) => {
          if (!running) return
          if (progress.game) games = [...games, progress.game]
          moves = progress.moves ?? 0
        },
      )
      stop()
    } catch (e) {
      stop((e as Error).message)
    }
  }

  onMount(() => {
    heading.focus({ preventScroll: true })
    window.scrollTo(0, 0)
    void start()
    return () => stop()
  })

  function download() {
    const rows = [
      ['配札番号', '席1のbot番号', '手数', '終局', ...labels.map((label) => label + ' 順位')],
      ...games.map((g) => [
        g.seed,
        ((seats.length - g.rotation) % seats.length) + 1,
        g.moves,
        g.ranks.length ? '終局' : '打ち切り',
        ...seats.map((_, i) => g.ranks[i] ?? ''),
      ]),
    ]
    const csv = rows.map((row) => row.map(csvCell).join(',')).join('\r\n')
    saveFile(new Blob(['\uFEFF', csv], { type: 'text/csv;charset=utf-8' }), 'bot-' + seed + '.csv')
  }
</script>

<div class="page">
  <div class="spread">
    <h1 bind:this={heading} tabindex="-1">botの連戦</h1>
    <button onclick={close}><ArrowLeft size={16} />編集に戻る</button>
  </div>
  <div class="stack panel">
    <div class="spread">
      <strong role="status" class="number">
        {running ? '実行中' : games.length === total ? '完了' : '中断'}　{games.length} / {total}局
      </strong>
      {#if running}
        <button onclick={() => stop()}>連戦を止める</button>
      {:else if games.length}
        <button onclick={download}>CSVを書き出す</button>
      {/if}
    </div>
    <progress value={games.length} max={total} aria-label="連戦の進み具合"></progress>
    <small class="number">
      配札番号{seed}から{deals}通り × {seats.length}席・1局{limit}手まで
      {#if running && games.length < total}
        <br />現在の配札番号{seed + Math.floor(games.length / seats.length)}　{moves}手目
      {/if}
    </small>
    {#if error}<pre class="error" role="alert">{error}</pre>{/if}
  </div>
  <section class="stack">
    <div class="spread">
      <h2>比較結果</h2>
      <strong class="number">集計 {summary.count}局・打ち切り {summary.cutoffs}局</strong>
    </div>
    <table aria-label="bot別の成績" class="number">
      <thead><tr><th>bot</th><th>1位</th><th>1位率</th><th>平均順位</th></tr></thead>
      <tbody>
        {#each summary.results as result, i}
          <tr>
            <td>{labels[i]}</td>
            <td>{result.wins}回</td>
            <td>{result.rate}</td>
            <td>{result.average}</td>
          </tr>
        {/each}
      </tbody>
    </table>
    {#if seats.length === 2 && summary.count}
      <p class="number">
        同じ配札の2局で1位の回数が多かったのは、bot1が{summary.pairs.first}通り、bot2が{summary
          .pairs.second}通りです。{summary.pairs.tied}通りは同数でした。
      </p>
    {/if}
    <small class="muted">
      bot番号は最初の席番号です。同じ配札で席を1つずつずらし、全席で終局した配札だけを集計します。同率1位はそれぞれ1回と数えます。
    </small>
    {#if referenceSource && current === referenceSource}
      <small class="warning">編集中のbotと比較用botは同じコードです。</small>
    {/if}
  </section>
  {#if games.length}
    <section class="stack">
      <h2>各局の順位と配札番号</h2>
      <div class="games">
        {#each games as game}
          <div class="stack">
            <strong class="number">
              配札番号{game.seed}・{game.moves}手{game.ranks.length ? '' : '（打ち切り）'}
            </strong>
            <div class="row">
              {#each seats as _, i}
                {@const player = (i + seats.length - game.rotation) % seats.length}
                <span class="number">
                  席{i + 1}　bot{player + 1}{game.ranks.length
                    ? '　' + game.ranks[player] + '位'
                    : ''}
                </span>
              {/each}
            </div>
          </div>
        {/each}
      </div>
    </section>
  {/if}
</div>

<style>
  progress {
    width: 100%;
    accent-color: var(--accent);
  }
  pre {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    font-size: var(--sm);
  }
  th:not(:first-child),
  td:not(:first-child) {
    text-align: right;
    white-space: nowrap;
  }
  .games .stack {
    gap: 4px;
    padding: 12px 0;
    border-bottom: 2px solid var(--line);
  }
  .games .row {
    gap: 4px 16px;
    font-size: var(--sm);
  }
  @media (max-width: 767px) {
    th,
    td {
      padding-inline: 4px;
      font-size: var(--sm);
    }
    .panel {
      padding: 16px;
    }
    th:last-child {
      white-space: normal;
      text-wrap: balance;
    }
  }
</style>
