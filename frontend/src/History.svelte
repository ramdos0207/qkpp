<script lang="ts">
  import { route, me, dateText } from './app'
  import { query, mutate } from './query'
  import type { Sheet } from './stats/model'
  import { presets } from './rules/types'
  import NoteList from './play/NoteList.svelte'
  import Trend from './stats/Trend.svelte'
  import { Star } from 'lucide-svelte'
  let preset = ''
  let ranked = false
  let onlyHall = false
  let mine = false
  let q = ''
  let limit = 30
  $: notes = $route[1] === 'notes'
  $: archive = $route[1] === 'archive'
  $: handle = $route[1] === 'user' ? $route[2] || '' : ''
  $: request = query<Sheet[]>('stats.history', { archive, handle }, !notes)
  $: list = ($request.data || []).filter(
    (s) =>
      (!preset || s.preset === preset) &&
      (!ranked || s.ranked) &&
      (!archive || ((!onlyHall || s.hall) && (!mine || s.stars))) &&
      (!q || s.players.some((p) => p.name.includes(q) || p.handle.includes(q))),
  )
  $: sorted = archive ? [...list].sort((a, b) => +b.hall - +a.hall || b.votes - a.votes) : list
</script>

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
        bind:value={q}
      />
      <select bind:value={preset} aria-label="ルール">
        <option value="">すべてのルール</option>
        {#each Object.entries(presets) as [k, v]}<option value={k}>{v}</option>{/each}
      </select>
      <label class="check"><input type="checkbox" bind:checked={ranked} />レート戦</label>
      {#if archive}
        <label class="check"><input type="checkbox" bind:checked={onlyHall} />殿堂入り</label>
        <label class="check"><input type="checkbox" bind:checked={mine} />自分が推薦</label>
      {/if}
    </div>
    {#if $request.error}<p class="error">{$request.error}</p>
    {:else if $request.data}
      {#if !archive && ranked && list.length}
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
              {#if game.public || game.players.some((p) => p.id === $me.id)}
                <a class="button" href={'#/replay/' + game.id}>局後検討</a>
              {:else}
                <small class="muted">非公開の対局</small>
              {/if}
            </div>
          </div>
        {:else}
          <div class="panel empty">
            {archive ? '推薦された対局はまだありません。' : '該当する対局はありません。'}
          </div>
        {/each}
      </div>
      {#if limit < sorted.length}<button on:click={() => (limit += 30)}>もっと見る</button>{/if}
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
