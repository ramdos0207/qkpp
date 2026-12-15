<script lang="ts">
  import { dateText } from '../app'
  import type { Catalog } from './learn'

  export let catalog: Catalog
  let filter = 'all'
  $: works = new Map(catalog.items.map((p) => [p.id, p]))
  $: marked = catalog.recent.reduce((n, r) => n + r.marked, 0)
  $: rows = catalog.recent.filter(
    (r) => filter === 'all' || (filter === 'marked' && r.marked) || (filter === 'miss' && !r.won),
  )
</script>

<section class="stack">
  <div class="spread">
    <h2>詰めの復習</h2>
    <a href="#/learn/puzzles">問題を探す</a>
  </div>
  {#if catalog.recent.length}
    <p>自分の手と最善手を比べ、迷ったところから解き直せます。最近の解答を最大24件表示します。</p>
    <nav class="tabs" aria-label="解答の絞り込み">
      {#each [['all', '最近の解答'], ['marked', '印を付けた手　' + marked + '手'], ['miss', '負け・解答表示']] as [key, label]}
        <button
          class:active={filter === key}
          aria-pressed={filter === key}
          on:click={() => (filter = key)}
        >
          {label}
        </button>
      {/each}
    </nav>
    {#if rows.length}
      <table>
        <thead><tr><th>作品</th><th>結果</th><th>復習</th></tr></thead>
        <tbody>
          {#each rows as r}
            <tr>
              <td>
                <a href={'#/learn/review/' + r.id + '/' + r.record}>
                  <strong>{works.get(r.id)?.title || '詰めの解答'}</strong>
                </a>
                <br /><small class="muted">{dateText(r.at, true)}</small>
              </td>
              <td class:accent={r.won}>{r.won ? '正解' : r.gaveUp ? '解答表示' : '負け'}</td>
              <td class="num">{r.marked ? r.marked + '手' : '—'}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {:else if filter === 'marked'}
      <p>復習に追加した手がありません。解いている途中で「この手を復習」に印を付けられます。</p>
    {:else}
      <p>最近の解答はすべて正解です。</p>
    {/if}
  {:else}
    <p>まだ解答がありません。詰めの問題を終えると、迷った手をここから見直せます。</p>
    <div><a class="button primary" href="#/learn/puzzles">詰めに挑戦</a></div>
  {/if}
</section>

<style>
  th:not(:first-child),
  td:not(:first-child) {
    width: 1%;
    white-space: nowrap;
  }
</style>
