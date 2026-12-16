<script lang="ts">
  import { route, me, dateText, jstDay } from './app'
  import { query, mutate } from './query'
  import type { Sheet } from './stats/model'
  import { presets } from './rules/types'
  import { matches as toPractice, practice } from './revisit/schedule'
  import NoteList from './play/NoteList.svelte'
  import Trend from './stats/Trend.svelte'
  import { Star } from 'lucide-svelte'
  import {
    initialFilters,
    initialSearch,
    matching,
    order,
    strategyFilter,
    moveLabels,
    searchParams,
    type MoveSearch,
  } from './stats/find'
  import MoveHits from './stats/MoveHits.svelte'
  import { saveFile } from './play/download'

  let filters = initialFilters()
  let draft = initialSearch()
  let search: MoveSearch | undefined
  let casual = false
  let limit = 30
  let details = false
  let path = ''
  $: notes = $route[1] === 'notes'
  $: archive = $route[1] === 'archive'
  $: handle = $route[1] === 'user' ? $route[2] || '' : ''
  function reset() {
    filters = initialFilters()
    draft = initialSearch()
    search = undefined
    casual = false
    limit = 30
  }
  function open(parts: string[], user: string, day: number) {
    const next = JSON.stringify([user, ...parts])
    if (next === path) return
    path = next
    reset()
    details = false
    if (window.history.state?.matchSearch?.path === path) {
      const saved = window.history.state.matchSearch
      filters = saved.filters
      search = saved.search
      draft = { ...(search ?? initialSearch()) }
      casual = saved.casual
      limit = saved.limit
      details = saved.details
    } else if (parts[1] === 'find') {
      const picked = strategyFilter(parts[2] || '', day)
      filters = picked.filters
      draft = picked.search
      search = { ...draft }
      casual = picked.casual
      details = true
    }
  }
  $: open($route, $me.id, $jstDay)
  function remember() {
    window.history.replaceState(
      { ...window.history.state, matchSearch: { path, filters, search, casual, limit, details } },
      '',
    )
  }
  function run() {
    search = searchParams(draft)
    limit = 30
  }
  function clearSearch() {
    search = undefined
    draft = initialSearch()
    if (filters.sort === 'search') filters.sort = ''
  }
  $: request = query<Sheet[]>('stats.history', { archive, handle, search }, !notes)
  $: list = ($request.data || []).filter(
    (g) => matching(g, filters, archive) && (!casual || !g.ranked),
  )
  $: sorted = order(list, filters.sort, archive)
  $: hits = list.reduce((n, g) => n + (g.search?.total || 0), 0)
  $: wins = list.filter((g) => g.won).length
  $: selected = !!search || casual || JSON.stringify(filters) !== JSON.stringify(initialFilters())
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
<div class="page">
  <div class="spread">
    <h1>
      {notes
        ? '局面のしおり'
        : archive
          ? '名局アーカイブ'
          : handle && handle !== $me.handle
            ? '@' + handle + ' の対局履歴'
            : '対局履歴'}
    </h1>
    <a href="#/play">対局ロビーへ</a>
  </div>
  <nav class="tabs">
    <a class:active={!archive && !handle && !notes} href="#/history">自分の対局</a>
    <a class:active={notes} href="#/history/notes">局面のしおり</a>
    <a class:active={archive} href="#/history/archive">名局アーカイブ</a>
    <a href="#/math/import">対面・数譜の取り込み</a>
  </nav>
  {#if notes}
    <NoteList />
  {:else}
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
      <label class="check">
        <input
          type="checkbox"
          bind:checked={filters.ranked}
          on:change={() => (casual = false)}
        />レート戦
      </label>
      {#if archive}
        <label class="check">
          <input type="checkbox" bind:checked={filters.onlyHall} />殿堂入り
        </label>
        <label class="check"><input type="checkbox" bind:checked={filters.mine} />自分が推薦</label>
      {/if}
    </div>
    <details bind:open={details}>
      <summary>数・札・戦術で探す{search ? '（検索中）' : ''}</summary>
      <form class="stack panel" on:submit|preventDefault={run}>
        <div class="form-grid">
          <label class="field">
            数・札の並び・式
            <input
              type="search"
              maxlength="512"
              placeholder="1213、QK、6=2*3"
              bind:value={draft.term}
            />
          </label>
          <label class="field">
            手の種類
            <select bind:value={draft.kind}>
              <option value="">すべての手</option>
              {#each Object.entries(moveLabels) as [id, label]}<option value={id}>
                  {label}
                </option>{/each}
            </select>
          </label>
          <label class="field">
            この手を指した人
            <select bind:value={draft.by}>
              <option value="">全員</option>
              <option value="self">
                {!archive && handle && handle !== $me.handle ? '@' + handle : '自分'}
              </option>
              <option value="other">対戦相手</option>
              <option value="winner">勝者</option>
              <option value="bot">bot</option>
            </select>
          </label>
          <label class="field">
            主札の枚数
            <select
              value={draft.cards ? 'exact' : draft.minCards ? 'min' : 'any'}
              on:change={(e) => {
                const n = draft.cards || draft.minCards || 1
                draft.minCards = e.currentTarget.value === 'min' ? n : 0
                draft.cards = e.currentTarget.value === 'exact' ? n : 0
              }}
            >
              <option value="any">指定なし</option><option value="exact">
                指定した枚数
              </option><option value="min">指定した枚数以上</option>
            </select>
          </label>
          {#if draft.cards !== 0}<label class="field">
              枚数<input required min="1" max="128" type="number" bind:value={draft.cards} />
            </label>
          {:else if draft.minCards !== 0}<label class="field">
              最低枚数<input required min="1" max="128" type="number" bind:value={draft.minCards} />
            </label>{/if}
        </div>
        <div class="row">
          <button class="primary">該当する手を探す</button>
          {#if search}<button type="button" class="link" on:click={clearSearch}>
              手の検索を解除
            </button>{/if}
          <label class="check">
            <input type="checkbox" bind:checked={draft.numericOnly} />戦術の集計対象に限る
          </label>
        </div>
        <small class="muted">
          1手ですべての条件を満たす局を探します。数・札・式は完全一致です。合成数出しは左辺の枚数で数えます。
        </small>
      </form>
    </details>
    <details>
      <summary>期間・対戦相手・結果</summary>
      <div class="form-grid panel">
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
            {#each Array.from(new Set(($request.data || [])
                  .map((g) => g.players.length)
                  .concat(filters.players || []))).sort((a, b) => a - b) as n}<option value={n}>
                {n}人
              </option>{/each}
          </select>
        </label>
        {#if !archive}<label class="field">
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
    </details>
    <div class="spread">
      <div class="row">
        {#if $request.data}
          <strong class="num" aria-live="polite">
            {list.length}局{archive || !list.length ? '' : ' ・ ' + wins + '勝'}{search
              ? ' ・ ' + hits + '手'
              : ''}
          </strong>
        {/if}
        {#if hits && search}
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
        <option value="">{archive ? '殿堂入り・推薦順' : '新しい順'}</option>
        {#if archive}<option value="recent">新しい順</option>{:else}<option value="votes">
            殿堂入り・推薦順
          </option>{/if}
        <option value="old">古い順</option><option value="moves">札を出した回数順</option>
        {#if search}<option value="search">該当する手の多い順</option>{/if}
      </select>
    </div>
    {#if filters.start && filters.end && filters.start > filters.end}<p class="error">
        終了日が開始日より前です。日付を入れ直してください。
      </p>{/if}
    {#if $request.error}<p class="error">{$request.error}</p>
    {:else if $request.data}
      {#if !archive && filters.ranked && list.length}
        <Trend history={list} />
      {/if}
      {#if archive}<p class="muted">
          プレイヤーが推薦した公開対局です。星を押すと推薦を切り替えます。
        </p>{/if}
      <div>
        {#each sorted.slice(0, limit) as game (game.id)}
          <div class="game">
            <div>
              <small class="muted">
                {dateText(game.at)}　{game.label}{game.official ? '' : '（改変あり）'}{game.ranked
                  ? ' ・ レート戦'
                  : ''}
              </small>
              <div class="row">
                {#each game.players as p, i}
                  <span class:accent={i === 0 || (game.team && i === 1)}>
                    {game.team ? (i < 2 ? '勝' : '敗') : i + 1 + '位'}　{p.name}
                  </span>
                {/each}
              </div>
            </div>
            <div>
              {#if game.hall}<span class="tag">殿堂入り</span>{/if}
              {#if !archive}
                <strong class:accent={game.won}>
                  {game.left
                    ? '途中退出'
                    : game.team
                      ? game.won
                        ? '勝利'
                        : '敗北'
                      : game.rank + '位'}
                </strong>
                {#if game.rating !== null}<small class="num">
                    {game.rating}（{game.delta! > 0 ? '+' : ''}{game.delta}）
                  </small>{/if}
              {/if}
            </div>
            <div class="row">
              {#if game.public && !$me.guest}
                <button
                  aria-label={game.stars ? '推薦を取り消す' : '名局に推薦'}
                  title={game.stars ? '推薦を取り消す' : '名局に推薦'}
                  aria-pressed={game.stars}
                  on:click={() => mutate('stats.star', { id: game.id, active: !game.stars })}
                >
                  <Star fill={game.stars ? 'currentColor' : 'none'} size={16} />{game.votes}
                </button>
                {#if $me.admin}<button
                    on:click={() => mutate('stats.hall', { id: game.id, active: !game.hall })}
                  >
                    {game.hall ? '殿堂から外す' : '殿堂入り'}
                  </button>{/if}
              {/if}
              {#if game.search || game.public || game.players.some((p) => p.id === $me.id)}
                <a class="button" href={'#/replay/' + game.id}>局後検討</a>
              {:else}
                <small class="muted">非公開の対局</small>
              {/if}
            </div>
            {#if game.search}<MoveHits {game} />{/if}
          </div>
        {:else}
          <div class="panel empty">
            {archive && !selected
              ? '推薦された対局はまだありません。'
              : '該当する対局はありません。'}
          </div>
        {/each}
      </div>
      {#if limit < sorted.length}<button on:click={() => (limit += 30)}>もっと見る</button>{/if}
      {#if !archive && (!handle || handle === $me.handle) && sorted.length}
        <details>
          <summary>対局履歴を書き出す</summary>
          <div class="stack panel">
            <small>
              絞り込み中の{sorted.length}局の日時、対局者名、順位、レート、検索に該当した手を含みます。招待リンクやチャットは含みません。
            </small>
            <div><button on:click={exportGames}>JSONを保存</button></div>
          </div>
        </details>
      {/if}
    {/if}
  {/if}
</div>

<style>
  input[type='search'] {
    flex: 1;
    min-width: min(224px, 100%);
  }
  select {
    width: auto;
  }
  .field input,
  .field select {
    min-width: 0;
    width: 100%;
  }
  .game {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto auto;
    gap: 24px;
    align-items: center;
    padding-block: 16px;
    border-bottom: 2px solid var(--line);
  }
  .game small {
    display: block;
  }
  [aria-pressed='true'] {
    color: var(--accent);
  }
  @media (max-width: 767px) {
    .game {
      grid-template-columns: 1fr auto;
      gap: 12px;
    }
    .game > :first-child {
      grid-column: span 2;
    }
  }
</style>
