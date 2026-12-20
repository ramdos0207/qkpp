<script lang="ts">
  import { numberInfo, prefs } from '../app'
  import Card from '../Card.svelte'
  import { query } from '../query'
  import { percent } from './model'
  import ShareBar from './ShareBar.svelte'

  type Counts = { count: number; answered: number }
  type Page = { total: number; rows: (Counts & { cards: string; number: string })[] }
  export let rows: (Counts & { size: number; digits: number })[]
  export let filters: {
    scope: string
    people: number
    preset: string
    matchType: string
    days: number
  }
  export let size: number
  let input = ''
  let term = ''
  let offset = 0
  let byValue = false
  const limit = 30

  $: sizes = [...new Set(rows.map((r) => r.size))].sort((a, b) => a - b)
  $: if (!sizes.includes(size)) size = sizes[0] ?? 0
  $: distribution = rows.filter((r) => r.size === size)
  $: total = distribution.reduce((n, r) => n + r.count, 0)
  $: answered = distribution.reduce((n, r) => n + r.answered, 0)
  $: details = query<Page>('stats.replies', { ...filters, size, term, offset, byValue }, size > 0)
  function search(value: string) {
    offset = 0
    input = term = value.trim().toUpperCase()
  }
</script>

{#snippet rates(row: Counts)}
  <td>
    <div class="spread number">
      <strong class="num">{percent(row.count, total)}</strong>
      <small class="muted">{row.count}手</small>
    </div>
    <ShareBar value={row.count} {total} />
  </td>
  <td>
    <div class="spread number">
      <strong class="num">{percent(row.answered, row.count)}</strong>
      <small class="muted">{row.answered}手</small>
    </div>
    <ShareBar value={row.answered} total={row.count} />
  </td>
{/snippet}

{#if total}
  <div class="spread">
    <label class="row">
      <strong>返しの枚数</strong>
      <select bind:value={size} on:change={() => search('')}>
        {#each sizes as n}<option value={n}>{n}枚</option>{/each}
      </select>
    </label>
    <div class="row number">
      <strong>全{total}手</strong>
      <span>さらに返された手 {answered}手（{percent(answered, total)}）</span>
    </div>
  </div>
  <small class="muted">
    出現率は{size}枚で正しく返した全{total}手に占める割合です。各行の返された割合は、そのうち同じ場で相手がさらに札を出した割合です。
  </small>
  <table aria-label="桁数別の返し">
    <thead><tr><th>数の大きさ</th><th>出現率</th><th>返された割合</th></tr></thead>
    <tbody>
      {#each distribution as row}
        <tr>
          <th scope="row">{row.digits ? row.digits + '桁' : 'Xの1枚出し'}</th>
          {@render rates(row)}
        </tr>
      {/each}
    </tbody>
  </table>
  <div class="spread">
    <h3>札の並びと数</h3>
    <form class="row" on:submit|preventDefault={() => search(input)}>
      <input
        type="search"
        aria-label="札の並びまたは数"
        placeholder="2TK、21013 など"
        maxlength="1728"
        bind:value={input}
      />
      <button type="submit">検索</button>
      {#if term}<button type="button" on:click={() => search('')}>解除</button>{/if}
      <select aria-label="返しの並び順" bind:value={byValue} on:change={() => (offset = 0)}>
        <option value={false}>出現率が高い順</option>
        <option value={true}>数が大きい順</option>
      </select>
    </form>
  </div>
  {#if $details.error}
    <p class="error">{$details.error}</p>
  {:else if $details.data}
    {@const page = $details.data}
    {#if page.rows.length}
      <table aria-label="札の並び別の返し">
        <thead><tr><th>主札と宣言値</th><th>出現率</th><th>返された割合</th></tr></thead>
        <tbody>
          {#each page.rows as row}
            <tr>
              <th scope="row">
                <div class="hand">
                  <div class="cards">
                    {#each row.cards as card}
                      <Card {card} size={Math.round((28 * $prefs.cardSize) / 100)} />
                    {/each}
                  </div>
                  <div class="row number">
                    <b>{row.cards}</b>
                    {#if row.number !== row.cards}
                      <button class="link number" on:click={() => numberInfo(row.number)}>
                        {row.number}
                      </button>
                    {/if}
                  </div>
                </div>
              </th>
              {@render rates(row)}
            </tr>
          {/each}
        </tbody>
      </table>
    {:else}
      <p class="empty">一致する手がありません。札の並びか数を変えてください。</p>
    {/if}
    {#if page.total > limit || offset > 0}
      <div class="row" role="group" aria-label="返しのページ送り">
        <button disabled={!offset} on:click={() => (offset -= limit)}>前へ</button>
        <span class="num">{offset / limit + 1} / {Math.ceil(page.total / limit)}</span>
        <button disabled={offset + limit >= page.total} on:click={() => (offset += limit)}>
          次へ
        </button>
      </div>
    {/if}
  {:else}
    <p class="muted">読み込み中です。</p>
  {/if}
  <small class="muted">
    オンライン対局が対象です。パスと誤宣言は返しに含みません。botの手は返されたかどうかの判定にだけ使います。
  </small>
{:else}
  <p class="empty">札のある場に返した記録がありません。集計範囲や絞り込みを変更してください。</p>
{/if}

<style>
  select {
    width: auto;
  }
  input {
    width: 12em;
  }
  table {
    table-layout: fixed;
  }
  th:first-child {
    width: 36%;
  }
  th[scope='row'] {
    color: var(--text);
  }
  td .spread {
    gap: 0 8px;
    margin-bottom: 4px;
  }
  .hand {
    display: flex;
    gap: 4px 12px;
    flex-wrap: wrap;
  }
  .cards {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .hand .number {
    word-break: break-all;
    text-align: left;
  }
  @media (max-width: 767px) {
    th:first-child {
      width: 40%;
    }
    td .spread {
      flex-direction: column;
      align-items: start;
    }
    td {
      font-size: var(--sm);
    }
    td small {
      font-size: var(--xs);
    }
  }
</style>
