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
  $effect(() => {
    if (previous !== table.winner) {
      previous = table.winner
      winner = ''
    }
  })
  const invited = $derived(table.players.includes($me.id))
  const href = $derived(tablePath(event.id, table, $me.id))
  const manage = $derived(host && event.status === 'playing' && event.round === table.round)
  function decide() {
    if (!winner || saving || winner === table.winner) return
    const msg =
      '第' +
      table.table +
      '卓を' +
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
      winner,
      previous: table.winner || undefined,
    })
  }
</script>

<div class="board stack" class:team={!!table.role}>
  <div class="spread">
    <small class="muted">
      第{table.table}卓 {table.role}
      {#if table.forfeit}（不戦勝）{/if}
    </small>
    {#if invited}<small class="accent">自分の卓</small>{/if}
  </div>
  <div class="players">
    {#each table.players as player, i}
      {#if i === 1}<small class="muted">対</small>{/if}
      <div class:accent={table.winner === player}>
        {#if table.winner === player}<strong>勝　</strong>{/if}{names.get(player)}
      </div>
    {/each}
  </div>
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
        {table.winner ? '訂正を確定' : event.onsite ? '結果を確定' : '不戦勝を確定'}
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
