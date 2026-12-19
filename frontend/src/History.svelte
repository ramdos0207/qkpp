<script lang="ts">
  import { features } from './features'
  import { tick } from 'svelte'
  import { call, route, me, dateText, jstDay } from './app'
  import { query, mutate } from './query'
  import type { Sheet } from './stats/model'
  import { presets } from './rules/types'
  import { matches as toPractice, practice } from './revisit/schedule'
  import Trend from './stats/Trend.svelte'
  import {
    initialFilters,
    matching,
    order,
    strategyFilter,
    moveLabels,
    type MoveSearch,
  } from './stats/find'
  import MoveHits from './stats/MoveHits.svelte'
  import { saveFile } from './play/download'

  let filters = initialFilters()
  let firstCards: number | null = null
  let search: MoveSearch | undefined
  let casual = false
  const perPage = 30
  let requestedPage = 1
  let results: HTMLDivElement
  let path = ''
  $: all = $route[1] === 'all'
  $: handle = $route[1] === 'user' ? $route[2] || '' : ''
  $: mine = !all && (!handle || handle === $me.handle)
  function reset() {
    filters = initialFilters()
    firstCards = null
    search = undefined
    casual = false
    requestedPage = 1
  }
  function open(parts: string[], user: string, day: number) {
    const next = JSON.stringify([user, ...parts])
    if (next === path) return
    path = next
    reset()
    if (window.history.state?.matchSearch?.path === path) {
      const saved = window.history.state.matchSearch
      filters = saved.filters
      search = saved.search
      firstCards = saved.firstCards ?? null
      casual = saved.casual
      requestedPage = saved.page ?? 1
    } else if (parts[1] === 'find') {
      const picked = strategyFilter(parts[2] || '', day)
      filters = picked.filters
      search = picked.search
      casual = picked.casual
    }
  }
  $: open($route, $me.id, $jstDay)
  function remember() {
    window.history.replaceState(
      { ...window.history.state, matchSearch: { path, filters, firstCards, search, casual, page } },
      '',
    )
  }
  async function changePage(target: number) {
    requestedPage = target
    await tick()
    results.focus({ preventScroll: true })
    results.scrollIntoView({ block: 'start' })
  }
  // The public feed is paged by the last room, so a new finish cannot shift the next page.
  const batchSize = 100
  let games: Sheet[] = []
  let more = false
  let loading = false
  let loadError = ''
  function firstPage(rows: Sheet[] | undefined, all: boolean) {
    games = rows ?? []
    more = all && games.length === batchSize
    loading = false
    loadError = ''
  }
  async function nextBatch(previous: Sheet[], firstCards?: number) {
    loading = true
    try {
      const rows = await call<Sheet[]>('stats.history', {
        scope: 'all',
        before: previous.at(-1)!.id,
        firstCards,
      })
      if (previous !== games) return
      more = rows.length === batchSize
      games = previous.concat(rows)
    } catch (error) {
      if (previous !== games) return
      loadError = (error as Error).message
    }
    loading = false
  }
  $: cards = firstCards ?? undefined
  $: request = query<Sheet[]>('stats.history', {
    ...(all ? { scope: 'all' } : { handle, search }),
    firstCards: cards,
  })
  $: firstPage($request.data, all)
  $: list = games.filter((g) => matching(g, filters) && (!casual || !g.ranked))
  // A different sort order needs every page. Otherwise stop once the next row is known.
  $: if (
    more &&
    !loading &&
    !loadError &&
    (filters.sort || list.length <= requestedPage * perPage)
  ) {
    void nextBatch(games, cards)
  }
  $: sizes = more
    ? Array.from({ length: 15 }, (_, i) => i + 2)
    : Array.from(new Set(games.map((g) => g.players.length).concat(filters.players || []))).sort(
        (a, b) => a - b,
      )
  $: sorted = order(list, filters.sort)
  $: pageCount = Math.max(1, Math.ceil(sorted.length / perPage))
  $: page = more ? requestedPage : Math.min(requestedPage, pageCount)
  $: start = (page - 1) * perPage
  $: hits = list.reduce((n, g) => n + (g.search?.total || 0), 0)
  $: wins = list.filter((g) => g.won).length
  $: selected =
    !!search ||
    firstCards != null ||
    casual ||
    JSON.stringify(filters) !== JSON.stringify(initialFilters())
  function exportGames() {
    const games = sorted.map(
      ({
        id,
        at,
        rank,
        won,
        left,
        players,
        team,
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
        team,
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
</script>

<svelte:window
  on:click|capture={(event) => {
    if (event.target instanceof Element && event.target.closest('a[href^="#/replay/"]')) remember()
  }}
/>
{#snippet pagination(position: string)}
  {#if pageCount > 1 || page > 1}
    <nav class="row pagination" aria-label={'対局一覧のページ送り（' + position + '）'}>
      <button disabled={page <= 1} on:click={() => changePage(page - 1)}>前へ</button>
      <span class="num" aria-live="polite">{page}{more ? '' : ' / ' + pageCount} ページ</span>
      <button disabled={page >= pageCount} on:click={() => changePage(page + 1)}>次へ</button>
    </nav>
  {/if}
{/snippet}
<div class="page" on:input={() => (requestedPage = 1)}>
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
  <div class="row">
    <input
      type="search"
      placeholder="プレイヤー名・IDで検索"
      aria-label="プレイヤー名・IDで検索"
      bind:value={filters.q}
    />
    <select bind:value={filters.preset} aria-label="ルール">
      <option value="">すべてのルール</option>
      <option value="custom">自作プリセット</option>
      {#each Object.entries(presets) as [k, v]}<option value={k}>{v}</option>{/each}
    </select>
    <label class="opening">
      最初の場
      <input
        type="number"
        aria-label="最初の場の枚数"
        inputmode="numeric"
        min="1"
        max="864"
        placeholder="指定なし"
        bind:value={firstCards}
      />枚
    </label>
    <label class="check">
      <input
        type="checkbox"
        bind:checked={filters.ranked}
        on:change={() => (casual = false)}
      />レート戦
    </label>
    {#if all}
      <label class="check">
        <input type="checkbox" bind:checked={filters.onlyHall} />殿堂入り
      </label>
    {/if}
  </div>
  {#if search}
    <div class="row">
      <strong>
        {search.cards ? search.cards + '枚出し' : moveLabels[search.kind]}を使った対局
      </strong>
      {#if features.stats}<a href="#/stats/numbers">成績・戦術に戻る</a>{/if}
    </div>
  {/if}
  <fieldset>
    <legend>期間・対戦相手{all ? '' : '・結果'}</legend>
    <div class="form-grid">
      <label class="field">
        開始日（日本時間）<input
          type="date"
          bind:value={filters.start}
          max={filters.end || undefined}
        />
      </label>
      <label class="field">
        終了日（日本時間）<input
          type="date"
          bind:value={filters.end}
          min={filters.start || undefined}
        />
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
      <label class="check">
        <input
          type="checkbox"
          bind:checked={casual}
          on:change={() => (filters.ranked = false)}
        />非レート戦のみ
      </label>
    </div>
  </fieldset>
  <div class="spread">
    <div class="row">
      {#if $request.data && (list.length || !more)}
        <strong class="row totals" aria-live="polite">
          <span class="num">{all ? '公開対局 ' : ''}{list.length}局{more ? '以上' : ''}</span>
          {#if !all && list.length}<span class="num">{wins}勝</span>{/if}
          {#if search}<span class="num">{hits}手{more ? '以上' : ''}</span>{/if}
        </strong>
      {/if}
      {#if features.learn && hits && search && !loading}
        <button
          on:click={() => {
            remember()
            practice('履歴の検索結果', toPractice(sorted))
          }}
        >
          該当する手を連続で復習
        </button>
      {/if}
      {#if selected}<button class="link" on:click={reset}>条件をすべて解除</button>{/if}
    </div>
    <select aria-label="並べ方" bind:value={filters.sort}>
      <option value="">新しい順</option>
      <option value="old">古い順</option><option value="turns">ターン数の多い順</option>
      {#if search}<option value="search">該当する手の多い順</option>{/if}
    </select>
  </div>
  {#if filters.start && filters.end && filters.start > filters.end}<p class="error">
      終了日が開始日より前です。日付を入れ直してください。
    </p>{/if}
  {#if $request.error}<p class="error">{$request.error}</p>
  {:else if !$request.data || (loading && filters.sort)}
    <p class="muted" role="status">対局を読み込んでいます。</p>
  {:else if $request.data}
    {#if features.stats && !all && filters.ranked && list.length}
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
              {#if game.hall}<span class="tag accent">殿堂入り</span>{/if}
            </div>
            <small class="row">
              <span>{game.ranked ? 'レート戦' : '非レート戦'}</span>
              <span>{game.players.length}人{game.team ? 'チーム戦' : '戦'}</span>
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
            {#each game.players as player, i}
              {@const won = game.team ? i < 2 : player.rank === 1}
              <li>
                <b class="num" class:accent={won}>
                  {game.team ? (won ? '勝利' : '敗北') : player.rank + '位'}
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
          <div class="actions">
            {#if game.search || game.public || game.players.some((p) => p.id === $me.id)}
              <a class="button" href={'#/replay/' + game.id}>局後検討</a>
            {/if}
            {#if game.public && $me.admin}
              <button
                class="link"
                on:click={() => mutate('stats.hall', { id: game.id, active: !game.hall })}
              >
                {game.hall ? '殿堂から外す' : '殿堂入り'}
              </button>
            {/if}
          </div>
          {#if game.search}<MoveHits {game} />{/if}
        </article>
      {:else}
        {#if !more}<div class="panel empty">
            {all && !selected ? '終局した公開対局はまだありません。' : '該当する対局はありません。'}
          </div>{/if}
      {/each}
      {@render pagination('下')}
    </div>
    {#if loadError}
      <div class="row">
        <span class="error">{loadError}</span>
        <button on:click={() => (loadError = '')}>再読み込み</button>
      </div>
    {:else if loading}
      <p class="muted" role="status">対局を読み込んでいます。</p>
    {/if}
    {#if mine && sorted.length}
      <details>
        <summary>対局履歴を書き出す</summary>
        <div class="stack panel">
          <small>
            絞り込み中の{sorted.length}局の日時、対局者名、順位、レート、ターン数、序盤の場を含みます。招待リンクやチャットは含みません。
          </small>
          <div><button on:click={exportGames}>JSONを保存</button></div>
        </div>
      </details>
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
    grid-template-columns: repeat(auto-fit, minmax(min(9.5rem, 100%), 1fr));
    gap: 12px;
    align-items: end;
  }
  .field input,
  .field select {
    min-width: 0;
    width: 100%;
  }
  .opening {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .opening input {
    width: 7em;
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
  .players,
  .actions {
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
  }
  .actions {
    gap: 8px;
    justify-items: end;
  }
  @media (max-width: 767px) {
    .game {
      grid-template-columns: minmax(0, 1fr) auto;
      gap: 12px;
    }
    .summary {
      grid-column: 1 / -1;
    }
    .summary .row {
      column-gap: 4px;
    }
  }
</style>
