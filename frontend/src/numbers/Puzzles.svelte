<script lang="ts">
  import { call, jstDay, online } from '../app'
  import { presets } from '../rules/types'
  import type { Catalog } from './learn'

  let catalog: Catalog | undefined
  let filter = 'all'
  let order = 'rating'
  let category = ''
  let error = ''
  let query = ''
  async function load(day: number) {
    try {
      const next = await call<Catalog>('learn.catalog')
      if (day !== $jstDay) return
      catalog = next
      error = ''
    } catch (e) {
      if (day === $jstDay) error = (e as Error).message
    }
  }
  $: if ($online) void load($jstDay)
  $: groups = [
    ...new Set(
      (catalog?.items ?? [])
        .filter((p) => p.collection)
        .map((p) => p.author + ' ・ ' + p.collection),
    ),
  ]
  $: rows = (catalog?.items ?? [])
    .filter(
      (p) =>
        (filter === 'all' ||
          (filter === 'solved' && p.solved) ||
          (filter === 'new' && !p.solved) ||
          (filter === 'mine' && p.mine) ||
          (filter === 'official' && p.official)) &&
        (!category || category === p.author + ' ・ ' + p.collection) &&
        (!query ||
          (p.title + p.author + p.collection).toLowerCase().includes(query.trim().toLowerCase())),
    )
    .sort((a, b) =>
      order === 'rating'
        ? a.rating - b.rating
        : order === 'stars'
          ? (b.average ?? 0) - (a.average ?? 0)
          : b.solves - a.solves,
    )
</script>

<div class="stack">
  <div class="spread">
    <h2>詰め素数大富豪</h2>
    {#if catalog}<strong class="num">問題レート　{catalog.rating}</strong>{/if}
  </div>
  <p>
    両者の手札と山札が見える局面から、最善を尽くすCPUに勝つと正解です。最初の勝敗で問題レートが変わります。
  </p>
  <nav class="tabs" aria-label="作品の絞り込み">
    {#each [['all', 'すべて'], ['new', '未クリア'], ['solved', 'クリア済み'], ['official', '公式'], ['mine', '自分の作品']] as [key, label]}
      <button class:active={filter === key} on:click={() => (filter = key)}>{label}</button>
    {/each}
  </nav>
  <div class="form-grid">
    <label class="field">
      題名・作者<input type="search" bind:value={query} placeholder="作品を探す" />
    </label>
    <label class="field">
      作品集
      <select bind:value={category}>
        <option value="">すべて</option>
        {#each groups as group}<option>{group}</option>{/each}
      </select>
    </label>
    <label class="field">
      並び順
      <select bind:value={order}>
        <option value="rating">問題レートが低い順</option>
        <option value="stars">評価が高い順</option>
        <option value="solved">正解者が多い順</option>
      </select>
    </label>
  </div>
  {#if catalog}
    {#if rows.length}
      <table>
        <thead><tr><th>作品</th><th>レート</th><th>正解者</th><th>評価</th></tr></thead>
        <tbody>
          {#each rows as p}
            <tr>
              <td>
                <a href={'#/learn/puzzles/' + p.id}><strong>{p.title}</strong></a>
                {#if p.id === catalog.today}<span class="tag">今日の問題</span>{/if}
                {#if p.solved}<span class="tag">正解</span>{/if}
                <br /><small class="muted">
                  {p.author}{p.collection ? ' ・ ' + p.collection : ''}{p.preset === 'standard'
                    ? ''
                    : ' ・ ' + presets[p.preset]}
                </small>
              </td>
              <td>{p.rating}</td><td>{p.solves}</td><td>{p.average?.toFixed(1) ?? '—'}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {:else}<p class="muted">該当する作品がありません。条件を変えてください。</p>{/if}
  {:else if error}
    <p role="alert" class="error">{error}</p>
    <div><button on:click={() => load($jstDay)}>再読み込み</button></div>
  {:else}<p>作品を読み込んでいます。</p>{/if}
</div>
