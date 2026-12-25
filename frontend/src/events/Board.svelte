<script lang="ts">
  import { me } from '../app'
  import { tablePath, type Change, type EventDetail, type Table } from './model'
  interface Props {
    event: EventDetail
    table: Table
    host: boolean
    saving: boolean
    change: Change
    names: Map<string, string>
  }

  let { event, table, host, saving, change, names }: Props = $props()
  let winner = $state('')
  let previous = $state('')
  let count = $state(0)
  $effect(() => {
    if (previous !== table.winner || count !== table.games.length) {
      count = table.games.length
      previous = table.winner
      winner = ''
    }
  })
  const invited = $derived(table.players.includes($me.id))
  const accessible = $derived(
    invited ||
      event.config.access === 'public' ||
      (event.config.access === 'club' && $me.clubs.some((c) => c.id === event.config.club)),
  )
  const href = $derived(event.onsite || accessible ? tablePath(event.id, table, $me.id) : '')
  const score = $derived(
    table.players.map((p) => table.games.filter((g) => g.winner === p).length).join(' – '),
  )
  const manage = $derived(
    host &&
      event.status === 'playing' &&
      !table.forfeit &&
      (event.mode === 'league' || event.round === table.round),
  )
  function decide() {
    if (!winner || saving || winner === table.winner) return
    const msg =
      '第' +
      table.table +
      '卓' +
      (event.onsite && event.target > 1
        ? 'の第' + (table.games.length + (table.winner ? 0 : 1)) + '局'
        : '') +
      'を' +
      names.get(winner) +
      'さんの' +
      (event.onsite ? '勝利' : '不戦勝') +
      'で' +
      (table.winner ? '訂正' : '確定') +
      'しますか？'
    if (!confirm(msg)) return
    void change(event.onsite ? 'result' : 'forfeit', {
      eventId: event.id,
      tableId: table.id,
      game: event.onsite ? table.games.length : undefined,
      room: event.onsite ? undefined : table.room,
      winner,
      previous: table.winner || undefined,
    })
  }
</script>

<div class="board stack" class:team={!!table.role}>
  <div class="spread">
    <small class="muted">
      第{table.table}卓 {table.role}
      {#if table.forfeit}{table.winner ? '（不戦勝）' : '（双方棄権）'}{/if}
      {#if event.target > 1 && !table.winner && !table.forfeit}
        第{table.games.length + 1}局{/if}
    </small>
    {#if invited}<small class="accent">自分の卓</small>{/if}
  </div>
  <div class="players">
    {#each table.players as player, i}
      {#if i === 1}{#if event.target > 1}<strong class="num">{score}</strong>{:else}<small
            class="muted"
          >
            対
          </small>{/if}{/if}
      <div class:accent={table.winner === player}>
        {#if table.winner === player}<strong>勝　</strong>{/if}{names.get(player)}
      </div>
    {/each}
  </div>
  {#if table.games.length && (event.target > 1 || table.forfeit || table.games.length > 1)}
    <details>
      <summary>各局の結果（{table.games.length}局）</summary>
      {#each table.games as game, i}
        <div class="spread">
          <span>第{i + 1}局　{game.winner ? names.get(game.winner) + ' 勝ち' : '引き分け'}</span>
          {#if game.room && accessible}<a href={'#/replay/' + game.room}>第{i + 1}局を検討</a>{/if}
        </div>
      {/each}
    </details>
  {/if}
  {#if href || (manage && !table.winner)}
    <div class="row">
      {#if href}
        <a class="button" class:primary={invited && !table.winner && !event.onsite} {href}>
          {event.onsite ? '審判・記録' : table.winner ? '局後検討' : invited ? '卓に入る' : '観戦'}
        </a>
      {/if}
      {#if manage && !table.winner}
        <button
          disabled={saving}
          onclick={() => change('notify', { tableId: table.id }, 'この卓の選手を呼び出しました。')}
        >
          選手を呼び出す
        </button>
      {/if}
    </div>
  {/if}
  {#if manage && (event.onsite || !table.winner)}
    <div class="row">
      <select bind:value={winner} aria-label="勝者">
        <option value="">勝者を選択</option>
        {#each table.players as p}<option value={p} disabled={p === table.winner}>
            {names.get(p)}
          </option>{/each}
      </select>
      <button disabled={saving || !winner || winner === table.winner} onclick={decide}>
        {table.winner
          ? '訂正を確定'
          : event.onsite
            ? event.target > 1
              ? '第' + (table.games.length + 1) + '局を登録'
              : '結果を確定'
            : '不戦勝を確定'}
      </button>
    </div>
  {/if}
</div>

<style>
  .board {
    gap: 8px;
    min-width: 0;
  }
  .board.team {
    border-top: 2px solid var(--line);
    margin-top: 4px;
    padding-top: 12px;
  }
  .players {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
    gap: 8px;
    align-items: center;
  }
  .players > div:last-child {
    text-align: right;
  }
  select {
    flex: 1 1 136px;
    max-width: 100%;
  }
  @media (max-width: 767px) {
    .players {
      font-size: var(--sm);
      letter-spacing: 0;
    }
  }
</style>
