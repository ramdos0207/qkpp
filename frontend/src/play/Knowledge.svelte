<script lang="ts">
  import { actionKey } from '../rules/expression'
  import { onDestroy } from 'svelte'
  import { X } from 'lucide-svelte'
  import { call, online } from '../app'
  import { levels, type Active } from './api'
  import { knowledge } from './scan'
  import type { Action, Candidate, Review } from '../rules/types'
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

  let dialog: HTMLDialogElement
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
  const actual = actionKey(room.view.log[index].action)
  type Row = { id: string; candidate: Candidate; positions: number[]; best: number }
  function matrix(results: typeof lists) {
    const map = new Map<string, Row>()
    for (const [k, list] of Object.entries(results)) {
      for (const [i, candidate] of list.entries()) {
        const id = actionKey(candidate.action)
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

<button
  class="link compare"
  aria-haspopup="dialog"
  disabled={busy || (!$online && !finished)}
  on:click={() => {
    pause()
    dialog.showModal()
    void compare()
  }}
>
  5段階の候補を見比べる
</button>
<dialog closedby="any" bind:this={dialog} aria-labelledby="compare-heading" on:close={stop}>
  <div class="stack">
    <div class="spread">
      <h2 id="compare-heading">5段階の候補を見比べる</h2>
      <button class="icon" aria-label="閉じる" on:click={() => dialog.close()}>
        <X size={20} />
      </button>
    </div>
    <small>各段階の候補を最大6手ずつ表示します。数字は候補の順番、横線は候補外です。</small>
    {#if !finished}
      <div class="row">
        {#if working}
          <button on:click={stop}>読み込みを止める</button>
        {:else}
          <button on:click={compare} disabled={!$online || busy}>続きを比較</button>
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
          <div class="panel">
            <SuggestedMove
              candidate={focused.candidate}
              {classic}
              base={cfg.base}
              {inspect}
              {tryLine}
              {busy}
              tryLabel="選んだ手を卓で試す"
            />
          </div>
        {/if}
        {#if tokens.length}
          <GoalAdd name="局後検討の候補と素因数" {tokens} />
        {/if}
      {:else}<small>条件に合う候補がありません。絞り込みを変えてください。</small>{/if}
    {/if}
  </div>
</dialog>

<style>
  dialog {
    width: 560px;
  }
  .compare {
    align-self: start;
    min-height: 32px;
  }
  .chart {
    max-height: min(320px, 32dvh);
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
  th button.link {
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
    padding: 8px 16px 16px;
  }
</style>
