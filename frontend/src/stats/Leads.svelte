<script lang="ts">
  import { percent } from './model'
  import ShareBar from './ShareBar.svelte'

  const outcomes = {
    miss: '誤宣言',
    unanswered: '返されずに場が流れる',
    lost: '相手が手番を取る',
    regained: '返し直して手番を取る',
    other: 'その他',
  }
  type Lead = {
    starter: boolean
    opening: boolean
    firstCards: number
    size: number
    outcome: keyof typeof outcomes
    count: number
    wins: number
  }
  export let rows: Lead[]
  export let side: string
  export let timing: string
  export let first: number
  export let selected: number
  const sum = (rows: Lead[]) => rows.reduce((n, row) => n + row.count, 0)
  function groupBySize(rows: Lead[]) {
    const counts = new Map<number, number>()
    for (const row of rows) counts.set(row.size, (counts.get(row.size) ?? 0) + row.count)
    return [...counts].sort(([a], [b]) => a - b)
  }
  $: fields = [...new Set(rows.map((row) => row.firstCards))].sort((a, b) => a - b)
  $: if (!fields.includes(first)) first = -1
  $: filtered = rows.filter(
    (row) =>
      (side === 'all' || row.starter === (side === 'first')) &&
      (timing === 'all' || row.opening === (timing === 'opening')) &&
      (first === -1 || row.firstCards === first),
  )
  $: total = sum(filtered)
  $: counts = groupBySize(filtered)
  $: size =
    counts.find(([n]) => n === selected)?.[0] ??
    counts.reduce((best, item) => (item[1] > best[1] ? item : best), [0, 0])[0]
  $: chosen = filtered.filter((r) => r.size === size)
  $: count = sum(chosen)
  $: result = Object.entries(outcomes).map(([key, label]) => {
    const matches = chosen.filter((r) => r.outcome === key)
    const wins = matches.reduce((n, row) => n + row.wins, 0)
    return { key, label, wins, losses: sum(matches) - wins }
  })
</script>

<div class="row filters">
  <label class="field">
    対局の先手・後手
    <select bind:value={side}>
      <option value="all">先手・後手</option>
      <option value="first">先手</option>
      <option value="later">後手</option>
    </select>
  </label>
  <label class="field">
    出すタイミング
    <select bind:value={timing}>
      <option value="all">すべての手</option>
      <option value="opening">初手</option>
      <option value="later">初手以外</option>
    </select>
  </label>
  <label class="field">
    最初の場の枚数
    <select bind:value={first}>
      <option value={-1}>すべての局</option>
      {#each fields as n}
        <option value={n}>{n ? n + '枚' : '場の成立なし'}</option>
      {/each}
    </select>
  </label>
</div>
<small class="muted">
  初手は各自が初めて空の場に出した手です。グロタンカット（57）とXの1枚出しは集計から除きます。
</small>

{#if total}
  <div class="analysis">
    <div class="stack">
      <div class="spread">
        <h3>枚数の選択率</h3>
        <small class="num muted">全{total}手</small>
      </div>
      <div class="sizes" role="group" aria-label="結果を見る枚数">
        {#each counts as [n, times]}
          <button class="number" aria-pressed={n === size} on:click={() => (selected = n)}>
            <span>{n}枚</span>
            <ShareBar {total} value={times} />
            <span class="num">{percent(times, total)}</span>
            <span class="muted">{times}手</span>
          </button>
        {/each}
      </div>
    </div>

    <section class="panel stack" aria-live="polite" aria-label="枚数別の結果">
      <div class="spread">
        <h3>{size}枚出しの結果</h3>
        <strong class="num">{count}手 ・ 選択率 {percent(count, total)}</strong>
      </div>
      <small class="muted">
        各結果と最終勝敗の割合は、{size}枚出し{count}手を100%として計算しています。
      </small>
      {#each result as item}
        {@const times = item.wins + item.losses}
        <div class="outcome">
          <div class="spread">
            <strong class:error={item.key === 'miss'}>{item.label}</strong>
            <span class="num">
              <small class="muted">{times}手</small>　<b>{percent(times, count)}</b>
            </span>
          </div>
          <ShareBar total={count} value={item.wins} rest={item.losses} />
          <div class="row breakdown">
            <span class="num">勝ち {percent(item.wins, count)}</span>
            <span class="num">負け {percent(item.losses, count)}</span>
          </div>
        </div>
      {/each}
    </section>
  </div>
{:else}
  <p class="empty">条件に合う手がありません。集計範囲や絞り込みを変更してください。</p>
{/if}
<section class="guide">
  <h3>集計の見方</h3>
  <p>
    オンライン対局で空の場に出した回数を数えます。後手は先手以外の全員です。最初の場の枚数は、その局で初めて場に札が残ったときの枚数です。
  </p>
  <p>
    場が流れた後に誰が手番を取ったかで分類します。相手のパスや誤宣言は返しに含みません。次の手番がないまま終局した場合などは「その他」です。botの手は応酬の判定にだけ使います。
  </p>
</section>

<style>
  .filters {
    gap: 12px;
  }
  .analysis {
    display: grid;
    grid-template-columns: minmax(0, 2fr) minmax(0, 3fr);
    align-items: start;
    gap: 24px;
  }
  .sizes {
    display: grid;
    gap: 4px;
    max-height: 28rem;
    overflow-y: auto;
    padding: 4px;
  }
  .sizes button {
    display: grid;
    grid-template-columns: minmax(2.5em, max-content) 1fr 3.5em minmax(3.5em, max-content);
    gap: 4px;
    text-align: right;
    padding: 8px;
    border-color: transparent;
  }
  .sizes button > :first-child {
    text-align: left;
  }
  .sizes button[aria-pressed='true'] {
    border-color: var(--accent);
    background: var(--subtle);
  }
  .outcome {
    display: grid;
    gap: 4px;
    font-size: var(--sm);
  }
  .outcome small {
    font-size: inherit;
  }
  .breakdown {
    gap: 4px 16px;
    justify-content: end;
  }
  .breakdown span::before {
    display: inline-block;
    content: '';
    margin-right: 4px;
    width: 12px;
    height: 12px;
    background: var(--accent);
  }
  .breakdown span + span::before {
    background: var(--muted);
  }
  .guide {
    color: var(--muted);
    font-size: var(--sm);
  }
  .guide p {
    margin-top: 8px;
  }
  @media (max-width: 767px) {
    .analysis {
      grid-template-columns: minmax(0, 1fr);
    }
    .sizes {
      max-height: 16rem;
    }
  }
</style>
