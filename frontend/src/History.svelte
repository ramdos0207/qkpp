<script lang="ts">
  import { tick, onDestroy } from 'svelte'
  import { call, route, me, dateText, jstDay, toast } from './app'
  import { query } from './query'
  import type { Sheet } from './stats/model'
  import { presets } from './rules/types'
  import Trend from './stats/Trend.svelte'
  import {
    initialFilters,
    batchSize,
    historyFilter,
    remaining,
    strategyFilter,
    moveLabels,
    type Filters,
    type MoveSearch,
  } from './stats/find'
  import MoveHits from './stats/MoveHits.svelte'
  import { saveFile } from './play/download'

  let filters = $state(initialFilters())
  let firstCards: number | null = $state(null)
  let search = $state<MoveSearch>()
  let expanded = $state(false)
  const perPage = 30
  let requestedPage = $state(1)
  let results = $state<HTMLDivElement>()!
  let path = ''
  function reset() {
    filters = initialFilters()
    firstCards = null
    search = undefined
    requestedPage = 1
  }
  function open(parts: string[], user: string, day: number) {
    const next = JSON.stringify([user, ...parts])
    if (next === path) return
    path = next
    expanded = false
    reset()
    if (window.history.state?.matchSearch?.path === path) {
      const saved = window.history.state.matchSearch
      filters = {
        ...saved.filters,
        rating:
          saved.filters.rating ?? (saved.casual ? 'casual' : saved.filters.ranked ? 'rated' : ''),
      }
      search = saved.search
      firstCards = saved.firstCards ?? null
      expanded = saved.expanded ?? true
      requestedPage = saved.page ?? 1
    } else if (parts[1] === 'find') {
      const picked = strategyFilter(parts[2] || '', day)
      filters = picked.filters
      search = picked.search
      expanded = true
    }
  }
  function remember() {
    window.history.replaceState(
      {
        ...window.history.state,
        matchSearch: $state.snapshot({ path, filters, firstCards, search, expanded, page }),
      },
      '',
    )
  }
  async function changePage(target: number) {
    requestedPage = target
    await tick()
    results.focus({ preventScroll: true })
    results.scrollIntoView({ block: 'start' })
  }
  let games = $state.raw<Sheet[]>([])
  let more = $state(false)
  let loading = $state(false)
  let loadError = $state('')
  let exporting = $state(false)
  let active = true
  onDestroy(() => (active = false))

  function firstPage(rows: Sheet[] | undefined) {
    games = rows ?? []
    more = rows?.length === batchSize
    loading = false
    loadError = ''
  }
  async function nextBatch(previous: Sheet[], params: object, complete: boolean) {
    loading = true
    try {
      const next = complete
        ? await remaining(previous, params, () => active && previous === games)
        : await call<Sheet[]>('stats.history', { ...params, before: previous.at(-1)!.id })
      if (previous !== games) return
      more = !complete && next.length === batchSize
      games = complete ? next : previous.concat(next)
    } catch (error) {
      if (previous !== games) return
      loadError = (error as Error).message
    }
    loading = false
  }
  const sizes = Array.from({ length: 15 }, (_, i) => i + 2)
  async function exportGames() {
    const current = params
    exporting = true
    try {
      const rows = more
        ? await remaining(sorted, current, () => active && current === params)
        : sorted
      if (active && current === params) saveGames(rows)
    } catch (error) {
      if (active) toast((error as Error).message, true)
    } finally {
      exporting = false
    }
  }
  function saveGames(rows: Sheet[]) {
    const games = rows.map(
      ({
        id,
        at,
        rank,
        won,
        left,
        players,
        label,
        official,
        ranked,
        rating,
        delta,
        moves,
        turns,
        fields,
        moreFields,
        search,
      }) => ({
        id,
        at: new Date(at).toISOString(),
        rank,
        won,
        left,
        players: players.map((p) => p.name),
        label,
        official,
        ranked,
        rating,
        delta,
        moves,
        turns,
        fields,
        moreFields,
        search,
      }),
    )
    saveFile(
      new Blob([JSON.stringify({ format: 'qk-history/1', games }, null, 2)], {
        type: 'application/json',
      }),
      'qk-history.json',
    )
  }
  const all = $derived($route[1] === 'all')
  const handle = $derived($route[1] === 'user' ? $route[2] || '' : '')
  const mine = $derived(!all && (!handle || handle === $me.handle))
  $effect(() => {
    open($route, $me.id, $jstDay)
  })
  const complete = $derived(filters.sort === 'search' || (!all && filters.rating === 'rated'))
  const params = $derived({
    ...(all ? { scope: 'all' } : { handle, search }),
    firstCards: firstCards ?? undefined,
    filter: historyFilter(complete ? { ...filters, sort: '' } : filters),
  })
  const request = $derived(query<Sheet[]>('stats.history', params, true, filters.q ? 180 : 0))
  $effect(() => {
    firstPage($request.data)
  })
  $effect(() => {
    if (more && !loading && !loadError && (complete || games.length <= requestedPage * perPage)) {
      void nextBatch(games, params, complete)
    }
  })
  const list = $derived(games)
  const sorted = $derived(
    filters.sort === 'search'
      ? list.slice().sort((a, b) => (b.search?.total ?? 0) - (a.search?.total ?? 0))
      : complete && filters.sort === 'old'
        ? list.slice().reverse()
        : complete && filters.sort === 'turns'
          ? list.slice().sort((a, b) => b.turns - a.turns)
          : list,
  )
  const pageCount = $derived(Math.max(1, Math.ceil(sorted.length / perPage)))
  const page = $derived(more ? requestedPage : Math.min(requestedPage, pageCount))
  const start = $derived((page - 1) * perPage)
  const hits = $derived(list.reduce((n, g) => n + (g.search?.total || 0), 0))
  const wins = $derived(list.filter((g) => g.won).length)
  const selected = $derived(
    !!search ||
      firstCards != null ||
      Object.entries(initialFilters()).some(
        ([key, value]) => filters[key as keyof Filters] !== value,
      ),
  )
</script>

<svelte:window
  onclickcapture={(event) => {
    if (event.target instanceof Element && event.target.closest('a[href^="#/replay/"]')) remember()
  }}
/>
{#snippet pagination(position: string)}
  {#if pageCount > 1 || page > 1}
    <nav class="row pagination" aria-label={'対局一覧のページ送り（' + position + '）'}>
      <button disabled={page <= 1} onclick={() => changePage(page - 1)}>前へ</button>
      <span class="num" aria-live="polite">{page}{more ? '' : ' / ' + pageCount} ページ</span>
      <button disabled={page >= pageCount} onclick={() => changePage(page + 1)}>次へ</button>
    </nav>
  {/if}
{/snippet}
<div class="page" oninput={() => (requestedPage = 1)}>
  <div class="spread">
    <h1>
      {handle && handle !== $me.handle ? '@' + handle + ' の対局履歴' : '対局履歴'}
    </h1>
    <a href="#/play">対局ロビーへ</a>
  </div>
  <nav class="tabs" aria-label="対局履歴">
    <a class:active={mine} aria-current={mine ? 'page' : undefined} href="#/history">
      自分の対局
    </a>
    <a class:active={all} aria-current={all ? 'page' : undefined} href="#/history/all">
      すべての対局
    </a>
  </nav>
  {#if search}
    <div class="row">
      <strong>
        {search.cards ? search.cards + '枚出し' : moveLabels[search.kind]}を使った対局
      </strong>
      <a href="#/stats/numbers">成績・戦術に戻る</a>
    </div>
  {/if}
  {#if games.length || selected || expanded}
    <div class="row">
      <input
        type="search"
        placeholder="プレイヤー名・IDで検索"
        aria-label="プレイヤー名・IDで検索"
        bind:value={filters.q}
      />
    </div>
    <details bind:open={expanded}>
      <summary>絞り込み</summary>
      <div class="form-grid">
        <label class="field">
          ルール
          <select bind:value={filters.preset}>
            <option value="">すべて</option>
            <option value="custom">自作プリセット</option>
            {#each Object.entries(presets) as [k, v]}<option value={k}>{v}</option>{/each}
          </select>
        </label>
        <label class="field">
          レート戦
          <select bind:value={filters.rating}>
            <option value="">すべて</option>
            <option value="rated">レート戦</option>
            <option value="casual">非レート戦</option>
          </select>
        </label>
        <label class="field">
          最初の場（枚）
          <input
            type="number"
            aria-label="最初の場の枚数"
            inputmode="numeric"
            min="1"
            max="864"
            placeholder="指定なし"
            bind:value={firstCards}
          />
        </label>
        <label class="field">
          開始日<input type="date" bind:value={filters.start} max={filters.end || undefined} />
        </label>
        <label class="field">
          終了日<input type="date" bind:value={filters.end} min={filters.start || undefined} />
        </label>
        <label class="field">
          対戦相手<select bind:value={filters.against}>
            <option value="">すべて</option><option value="human">対人のみ</option><option
              value="bot"
            >
              botを含む
            </option>
          </select>
        </label>
        <label class="field">
          対局人数<select bind:value={filters.players}>
            <option value={0}>指定なし</option>
            {#each sizes as n}<option value={n}>
                {n}人
              </option>{/each}
          </select>
        </label>
        {#if !all}<label class="field">
            結果<select bind:value={filters.outcome}>
              <option value="">すべて</option><option value="won">勝利</option><option value="lost">
                敗北
              </option><option value="left">途中退出</option>
            </select>
          </label>{/if}
        <label class="field">
          ルールの変更<select bind:value={filters.custom}>
            <option value="">指定なし</option><option value="official">公式のみ</option><option
              value="custom"
            >
              改変あり
            </option>
          </select>
        </label>
      </div>
    </details>
  {/if}
  <div class="spread">
    <div class="row">
      {#if $request.data && (list.length || !more)}
        <strong class="row totals" aria-live="polite">
          <span class="num">{all ? '公開対局 ' : ''}{list.length}局{more ? '以上' : ''}</span>
          {#if !all && list.length}<span class="num">{wins}勝{more ? '以上' : ''}</span>{/if}
          {#if search}<span class="num">{hits}手{more ? '以上' : ''}</span>{/if}
        </strong>
      {/if}
      {#if selected}<button class="link" onclick={reset}>条件をすべて解除</button>{/if}
    </div>
    {#if games.length || selected}
      <select aria-label="並べ方" bind:value={filters.sort}>
        <option value="">新しい順</option>
        <option value="old">古い順</option><option value="turns">ターン数の多い順</option>
        {#if search}<option value="search">該当する手の多い順</option>{/if}
      </select>
    {/if}
  </div>
  {#if filters.start && filters.end && filters.start > filters.end}<p class="error">
      終了日が開始日より前です。日付を入れ直してください。
    </p>{/if}
  {#if $request.error}<p class="error">{$request.error}</p>
  {:else if !$request.data || (loading && complete)}
    <p class="muted" role="status">対局を読み込んでいます。</p>
  {:else if $request.data}
    {#if !all && filters.rating === 'rated' && list.length && !more}
      <Trend history={list} />
    {/if}
    <div class="results" bind:this={results} tabindex="-1">
      {@render pagination('上')}
      {#each sorted.slice(start, start + perPage) as game (game.id)}
        <article class="game">
          <div class="summary">
            <div class="row">
              <strong>{game.label}</strong>
              {#if !all}<small class="muted">{game.public ? '公開' : '非公開'}</small>{/if}
              {#if !game.official}<span class="tag">
                  {game.preset === 'custom' ? '自作' : '改変あり'}
                </span>{/if}
            </div>
            <small class="row">
              <span>{game.ranked ? 'レート戦' : '非レート戦'}</span>
              <span>{game.players.length}人戦</span>
              <span class="num">{game.turns}ターン</span>
            </small>
            <time class="number muted" datetime={new Date(game.at).toISOString()}>
              {dateText(game.at)}
            </time>
            <small
              class="fields num"
              title="最初の3つの場の枚数と、場を作った手と返した手の合計です。"
            >
              {#if game.fields.length}
                <span class="sr-only">場の枚数と継続ターン数</span>
                {#each game.fields as field, i}
                  <span>
                    {i ? '→' : ''}{field.cards}枚×{field.turns}{game.moreFields &&
                    i === game.fields.length - 1
                      ? '…'
                      : ''}
                  </span>
                {/each}
              {:else}
                <span class="muted">場なし</span>
              {/if}
            </small>
          </div>
          <ol class="players">
            {#each game.players as player}
              {@const won = player.rank === 1}
              <li>
                <b class="num" class:accent={won}>
                  {player.rank}位
                </b>
                <div class="row">
                  <span>{player.name}</span>
                  {#if player.id === $me.id}<span class="tag">自分</span>{/if}
                  {#if player.handle && player.handle !== player.name}
                    <small class="muted">@{player.handle}</small>
                  {/if}
                  {#if player.left}<small class="muted">途中退出</small>{/if}
                  {#if player.rating !== null}
                    <small class="num rating">
                      <span class="sr-only">
                        レート
                      </span>{player.rating}{#if player.delta !== null}（{player.delta > 0
                          ? '+'
                          : ''}{player.delta}）{/if}
                    </small>
                  {/if}
                </div>
              </li>
            {/each}
          </ol>
          {#if game.search || game.public || game.players.some((p) => p.id === $me.id)}
            <a class="button" href={'#/replay/' + game.id}>局後検討</a>
          {/if}
          {#if game.search}<MoveHits {game} />{/if}
        </article>
      {:else}
        {#if !more}<div class="panel empty">
            {#if mine && !selected}まだ対局していません。
            {:else if all && !selected}終局した公開対局はまだありません。
            {:else}該当する対局はありません。{/if}
          </div>{/if}
      {/each}
      {@render pagination('下')}
    </div>
    {#if loadError}
      <div class="row">
        <span class="error">{loadError}</span>
        <button onclick={() => (loadError = '')}>再読み込み</button>
      </div>
    {:else if loading}
      <p class="muted" role="status">対局を読み込んでいます。</p>
    {/if}
    {#if mine && sorted.length}
      <section class="stack panel">
        <h2>対局履歴を書き出す</h2>
        <small>
          絞り込み中の{more
            ? '全対局'
            : sorted.length + '局'}を書き出します。招待リンクやチャットは含みません。
        </small>
        <div>
          <button disabled={exporting || (complete && more)} onclick={exportGames}>
            {exporting ? '読み込み中…' : 'JSONを保存'}
          </button>
        </div>
      </section>
    {/if}
  {/if}
</div>

<style>
  .page {
    gap: 16px;
  }
  input[type='search'] {
    flex: 1;
    min-width: min(16em, 100%);
  }
  select {
    width: auto;
  }
  .form-grid {
    margin-top: 12px;
    grid-template-columns: repeat(auto-fit, minmax(min(9.5rem, 100%), 1fr));
    gap: 12px;
    align-items: end;
  }
  .field input,
  .field select {
    min-width: 0;
    width: 100%;
  }
  .results {
    scroll-margin-top: 16px;
  }
  .pagination {
    justify-content: center;
    padding-block: 8px;
  }
  .fields {
    display: flex;
    flex-wrap: wrap;
  }
  .fields span {
    white-space: nowrap;
  }
  .totals {
    row-gap: 0;
  }
  .game {
    display: grid;
    grid-template-columns: min(25rem, 50%) minmax(0, 1fr) auto;
    gap: 16px 24px;
    align-items: center;
    padding-block: 16px;
    border-bottom: 2px solid var(--line);
  }
  .summary,
  .players {
    display: grid;
    gap: 4px;
    min-width: 0;
  }
  .summary {
    grid-template-columns: 42% minmax(0, 1fr);
    column-gap: 12px;
    align-items: baseline;
  }
  .summary .row,
  .players .row {
    row-gap: 0;
  }
  .players {
    list-style: none;
    padding: 0;
  }
  .players li {
    display: grid;
    grid-template-columns: 2.5em minmax(0, 1fr);
    align-items: baseline;
    gap: 8px;
  }
  time,
  .players b {
    font-size: var(--sm);
  }
  .rating {
    margin-left: auto;
    white-space: normal;
    overflow-wrap: anywhere;
  }
  .players .row {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  @media (max-width: 767px) {
    .game {
      grid-template-columns: minmax(0, 1fr) auto;
      gap: 12px;
    }
    .game > .button,
    .players,
    .summary {
      grid-column: 1 / -1;
    }
    .summary .row {
      column-gap: 4px;
    }
  }
</style>
