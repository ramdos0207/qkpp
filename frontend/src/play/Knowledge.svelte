<script lang="ts">
  import { onDestroy } from 'svelte'
  import { call, online } from '../app'
  import { levels, type Active } from './api'
  import { knowledge } from './scan'
  import type { Action, Candidate, Review } from '../rules/types'
  import { notation } from '../numbers/notation'
  import { practiceParts } from '../numbers/practice-parts'
  import GoalAdd from '../stats/GoalAdd.svelte'
  import SuggestedMove from './SuggestedMove.svelte'
  import { cardsOnly } from './mode'

  export let room: Active
  export let secret: string
  export let index: number
  export let current: Review
  export let level: number
  export let busy: boolean
  export let pause: () => void
  export let inspect: (n: string) => void
  export let tryLine: (first?: Action, line?: Action[]) => void

  let open = false
  let working = false
  let version = 0
  let error = ''
  let filter = 0
  let changed = false
  let lists: Record<number, Candidate[]> = {}
  let selected = ''
  const titles = levels.slice(1)
  const cfg = room.config.settings
  const classic = cardsOnly(cfg)
  const signature = (a: Action) =>
    JSON.stringify([
      a.type,
      a.cards ?? [],
      a.jokers ?? [],
      (a.factors ?? []).map((f) => [f.cards, f.exponent]),
    ])
  const actual = signature(room.view.log[index].action)
  type Row = { id: string; candidate: Candidate; positions: number[]; best: number }
  function matrix(results: typeof lists) {
    const map = new Map<string, Row>()
    for (const [k, list] of Object.entries(results)) {
      for (const [i, candidate] of list.entries()) {
        const id = signature(candidate.action)
        const row: Row = map.get(id) ?? { id, candidate, positions: Array(5).fill(0), best: i + 1 }
        row.positions[Number(k) - 1] = i + 1
        row.best = Math.min(row.best, i + 1)
        if ((candidate.line?.length ?? 0) > (row.candidate.line?.length ?? 0))
          row.candidate = candidate
        map.set(id, row)
      }
    }
    return [...map.values()].sort(
      (a, b) =>
        a.best - b.best || b.positions.filter(Boolean).length - a.positions.filter(Boolean).length,
    )
  }
  $: rows = matrix(lists)
  $: finished = Object.keys(lists).length === 5
  $: visible = rows.filter(
    (r) =>
      (!changed || new Set(r.positions).size > 1) &&
      (!filter || (!r.positions[filter - 1] && r.positions.some((pos, i) => i >= filter && pos))),
  )
  $: focused =
    visible.find((r) => r.id === selected) ?? visible.find((r) => r.id === actual) ?? visible[0]
  $: tokens =
    classic || cfg.base !== 10
      ? []
      : [
          ...new Set(
            visible.flatMap((r) =>
              practiceParts(r.candidate)
                .map((p) => p.token)
                .filter(Boolean),
            ),
          ),
        ]
  function stop() {
    working = false
    version++
  }
  onDestroy(stop)
  async function compare() {
    if (busy || working || finished) return
    pause()
    working = true
    error = ''
    const id = ++version
    lists[level] = current.candidates
    try {
      for (let n = 1; n <= 5; n++) {
        if (lists[n]) continue
        const result = await call<Review>('play.review', {
          id: room.id,
          key: secret,
          index,
          level: n,
        })
        if (id !== version) return
        lists[n] = result.candidates
      }
    } catch (e) {
      if (id === version) error = (e as Error).message
    } finally {
      if (id === version) working = false
    }
  }
</script>

<details bind:open on:toggle={(e) => (e.currentTarget.open ? pause() : stop())}>
  <summary>5段階の候補を見比べる</summary>
  {#if open}
    <div class="inner stack">
      <small>
        同じ局面で各レベルが提案する手を最大6件ずつ並べます。探索する範囲や優先順位が異なるため、高いレベルでも同じ手が出るとは限りません。
      </small>
      {#if !finished}
        <div class="row">
          {#if working}
            <button on:click={stop}>読み込みを止める</button>
          {:else}
            <button on:click={compare} disabled={!$online || busy}>
              {Object.keys(lists).length ? '続きを比較' : 'この手番を比較する'}
            </button>
          {/if}
          {#if Object.keys(lists).length}<small role="status">
              {Object.keys(lists).length} / 5段階
            </small>{/if}
        </div>
        {#if error}<p role="alert" class="error">{error}</p>{/if}
      {:else if !rows.length}
        <small>どのレベルでも候補が見つかりませんでした。</small>
      {:else}
        <div class="row">
          <select aria-label="比較で表示する候補" bind:value={filter}>
            <option value={0}>すべての候補</option>
            {#each titles.slice(0, 4) as title, i}
              <option value={i + 1}>{title}になく、上の段階にある手</option>
            {/each}
          </select>
          <label class="check">
            <input type="checkbox" bind:checked={changed} />違いのある手だけ
          </label>
        </div>
        {#if filter && !classic}<small>{levels[filter]}は{knowledge[filter]}</small>{/if}
        {#if visible.length}
          <small>数字は候補の順番、横線は候補外です。手を選ぶと使う札と理由が分かります。</small>
          <div class="scroll chart">
            <table>
              <thead>
                <tr>
                  <th>手</th>{#each titles as title}<th>{title}</th>{/each}
                </tr>
              </thead>
              <tbody>
                {#each visible as row}
                  <tr class:selected={focused === row}>
                    <th scope="row">
                      <button
                        class="link"
                        aria-pressed={focused === row}
                        on:click={() => (selected = row.id)}
                      >
                        {row.candidate.text}{row.id === actual ? '（本譜）' : ''}
                      </button>
                    </th>
                    {#each row.positions as rank}<td class:accent={rank === 1} class:muted={!rank}>
                        {rank || '–'}
                      </td>{/each}
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
          {#if focused}
            {@const choice = focused.candidate}
            <div class="panel stack">
              {#key focused.id}
                <SuggestedMove candidate={choice} {classic} base={cfg.base} {pause} {inspect} />
              {/key}
              <small>{choice.reason}</small>
              {#if choice.line && choice.line.length > 1}
                <small>
                  {choice.line.some((a) => a.type === 'pass')
                    ? '相手のパスを仮定した例'
                    : '上がり方の例'}
                </small>
                <div class="num scroll">{choice.line.map(notation).join(' → ')}</div>
              {/if}
              <div class="row">
                <button on:click={() => tryLine(choice.action)} disabled={busy || !$online}>
                  選んだ手を卓で試す
                </button>
                {#if choice.line && choice.line.length > 1}
                  <button
                    on:click={() => tryLine(undefined, choice.line)}
                    disabled={busy || !$online}
                  >
                    続きも見る
                  </button>
                {/if}
              </div>
            </div>
          {/if}
          {#if tokens.length}
            <GoalAdd name="局後検討の候補と素因数" {tokens} />
          {/if}
        {:else}<small>条件に合う候補がありません。絞り込みを変えてください。</small>{/if}
      {/if}
    </div>
  {/if}
</details>

<style>
  .inner {
    padding: 12px 0;
    gap: 12px;
  }
  .chart {
    max-height: 320px;
    overflow: auto;
    overscroll-behavior: contain;
  }
  table {
    font-size: var(--sm);
    font-variant-numeric: tabular-nums;
    letter-spacing: 0;
  }
  thead th {
    position: sticky;
    top: 0;
    background: var(--bg);
  }
  th,
  td {
    padding: 4px;
    white-space: nowrap;
    text-align: center;
  }
  th:first-child {
    text-align: left;
  }
  tr.selected {
    background: var(--subtle);
  }
  tr.selected th {
    border-inline-start: 4px solid var(--accent);
  }
  td.accent {
    font-weight: 700;
  }
  button.link {
    font-variant-numeric: tabular-nums;
    letter-spacing: 0;
    text-align: left;
    max-width: 144px;
    overflow: hidden;
    text-overflow: ellipsis;
    display: block;
    white-space: nowrap;
  }
  select {
    max-width: 100%;
  }
  .panel {
    gap: 8px;
  }
</style>
