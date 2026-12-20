<script lang="ts">
  import Pager from '../Pager.svelte'
  import { call, jstDay, me, online } from '../app'
  import { presets } from '../rules/types'
  import type { Catalog, Puzzle } from './learn'
  import { noCpuTurnLabel } from './position'

  let catalog: Catalog | undefined
  let filter = 'all'
  let order = 'rating'
  let category = ''
  let preset = ''
  let expanded = false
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
  function groupKey(p: Puzzle) {
    const author = p.official ? 'official' : 'user:' + (p.handle || p.author)
    return author + '/' + p.collection
  }
  function collections(items: Puzzle[]) {
    const groups = new Map<
      string,
      { title: string; count: number; solved: number; official: boolean }
    >()
    for (const p of items) {
      if (!p.collection) continue
      const id = groupKey(p)
      const group = groups.get(id) || {
        title: p.author + ' ・ ' + p.collection,
        count: 0,
        solved: 0,
        official: p.official,
      }
      group.count++
      if (p.solved) group.solved++
      groups.set(id, group)
    }
    return Array.from(groups).sort(
      ([, a], [, b]) =>
        Number(b.official) - Number(a.official) || a.title.localeCompare(b.title, 'ja'),
    )
  }
  $: groups = collections(catalog?.items ?? [])
  $: term = query.normalize('NFKC').trim().toLowerCase()
  $: rows = (catalog?.items ?? [])
    .filter(
      (p) =>
        (filter === 'all' ||
          (filter === 'solved' && p.solved) ||
          (filter === 'new' && !p.solved) ||
          (filter === 'mine' && p.mine) ||
          (filter === 'official' && p.official)) &&
        (!category || category === groupKey(p)) &&
        (!preset || preset === p.preset) &&
        (!term ||
          (p.title + p.author + p.collection).normalize('NFKC').toLowerCase().includes(term)),
    )
    .sort((a, b) => (order === 'rating' ? a.rating - b.rating : b.solves - a.solves))
  const pageSize = 50
  let page = 0
  $: resetPage(filter, order, category, preset, term)
  function resetPage(..._inputs: unknown[]) {
    page = 0
  }
  $: shown = rows.slice(page * pageSize, (page + 1) * pageSize)
</script>

{#if error}
  <p role="alert" class="error">{error}</p>
  <div><button on:click={() => load($jstDay)}>再読み込み</button></div>
{:else if !catalog}
  <p role="status">
    {$online
      ? '作品を読み込んでいます。'
      : '作品の取得には接続が必要です。オンラインに戻ると自動で読み込みます。'}
  </p>
{:else}
  <div class="stack">
    <h2>詰め素数大富豪</h2>
    <p>
      両者の手札と山札が見える局面から、CPUより先に札を出し切ると正解です。手番を渡せない作品には条件を表示します。問題ごとの最初の勝敗でレートが変わります。
    </p>
    {#if $me.guest}
      <small>
        ゲストの成績は日本時間の当日分のみです。
        <a href="#/user/register">
          今日中に登録
        </a>すると記録を引き継ぎ、成績が順位表の対象になります。
      </small>
    {/if}
    <nav class="tabs" aria-label="作品の絞り込み">
      {#each [['all', 'すべて'], ['new', '未クリア'], ['solved', 'クリア済み'], ['official', '公式'], ['mine', '自作']] as [key, label]}
        <button
          class:active={filter === key}
          aria-pressed={filter === key}
          on:click={() => (filter = key)}
        >
          {label}
        </button>
      {/each}
    </nav>
    <div class="mobile spread">
      <button
        aria-expanded={expanded}
        aria-controls="puzzle-filters"
        on:click={() => (expanded = !expanded)}
      >
        検索・並べ替え
      </button>
      {#if term || category || preset || order !== 'rating'}
        <button
          class="link"
          on:click={() => {
            query = category = preset = ''
            order = 'rating'
          }}
        >
          条件をリセット
        </button>
      {/if}
    </div>
    <div id="puzzle-filters" class="form-grid" class:collapsed={!expanded}>
      <label class="field">
        題名・作者<input type="search" bind:value={query} placeholder="作品を探す" />
      </label>
      <label class="field">
        作品集
        <select bind:value={category}>
          <option value="">すべて</option>
          {#each groups as [id, group]}
            <option value={id}>{group.title}（{group.solved}/{group.count}）</option>
          {/each}
        </select>
      </label>
      <label class="field">
        ルール
        <select bind:value={preset}>
          <option value="">すべて</option>
          {#each Object.entries(presets) as [key, label]}
            <option value={key}>{label}</option>
          {/each}
        </select>
      </label>
      <label class="field">
        並び順
        <select bind:value={order}>
          <option value="rating">問題レートが低い順</option>
          <option value="solved">正解者が多い順</option>
        </select>
      </label>
    </div>
    <div class="spread">
      <small>{rows.length}問　正解済み {rows.filter((p) => p.solved).length}問</small>
      <strong class="num">自分のレート　{catalog.rating}</strong>
    </div>
    {#if rows.length}
      <Pager label="詰めのページ送り" total={rows.length} size={pageSize} bind:page />
      <table>
        <thead><tr><th>作品</th><th>レート</th><th>正解者</th></tr></thead>
        <tbody>
          {#each shown as p (p.id)}
            <tr>
              <td>
                <a href={'#/learn/puzzles/' + p.id}><strong>{p.title}</strong></a>
                {#if p.id === catalog.today}<span class="tag">今日の問題</span>{/if}
                {#if p.solved}<span class="tag">正解</span>{/if}
                {#if p.noCpuTurn}<span class="tag">{noCpuTurnLabel}</span>{/if}
                <br /><small class="muted">
                  {p.author}{p.collection ? ' ・ ' + p.collection : ''}{p.preset === 'standard'
                    ? ''
                    : ' ・ ' + presets[p.preset]}
                </small>
              </td>
              <td>{p.rating}</td><td>{p.solves}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {:else}<p class="muted">該当する作品がありません。条件を変えてください。</p>{/if}
  </div>
{/if}

<style>
  .mobile {
    display: none;
  }
  th:not(:first-child),
  td:not(:first-child) {
    white-space: nowrap;
    width: 1%;
  }
  @media (max-width: 767px) {
    .mobile {
      display: flex;
    }
    .collapsed {
      display: none;
    }
    table {
      font-size: var(--sm);
    }
  }
</style>
