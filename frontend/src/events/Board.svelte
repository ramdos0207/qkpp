<script lang="ts">
  import { me } from '../app'
  import { tablePath, type Change, type EventDetail, type Table } from './model'
  export let event: EventDetail
  export let table: Table
  export let host: boolean
  export let saving: boolean
  export let change: Change
  export let names: Map<string, string>
  let winner = ''
  let editing = false
  let previous = ''
  $: if (previous !== table.winner) {
    previous = table.winner
    winner = ''
    editing = false
  }
  $: invited = table.players.includes($me.id)
  $: href = tablePath(event.id, table, $me.id)
  $: manage = host && event.status === 'playing' && event.round === table.round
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
          on:click={() => change('notify', { tableId: table.id }, 'この卓の選手を呼び出しました。')}
        >
          選手を呼び出す
        </button>
      {/if}
    </div>
  {/if}
  {#if manage && (event.onsite || !table.winner)}
    <details bind:open={editing}>
      <summary>
        {table.winner ? '結果を訂正' : event.onsite ? '結果入力' : '開始前の不戦勝'}
      </summary>
      <div class="row">
        <select bind:value={winner} aria-label="勝者">
          <option value="">勝者を選択</option>
          {#each table.players as p}<option value={p} disabled={p === table.winner}>
              {names.get(p)}
            </option>{/each}
        </select>
        <button disabled={saving || !winner || winner === table.winner} on:click={decide}>
          {table.winner ? '訂正を確定' : '結果を確定'}
        </button>
      </div>
    </details>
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
  details {
    font-size: var(--sm);
  }
  summary {
    padding-block: 8px;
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
