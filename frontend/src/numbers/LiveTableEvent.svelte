<script module lang="ts">
  import type { Identity } from '../app'

  export type EventTable = {
    name: string
    target: number
    games: { winner: string; room: string }[]
    table: number
    players: Identity[]
    host: boolean
    role: string
    round: number
    winner: string
  }
</script>

<script lang="ts">
  import { me, online } from '../app'

  interface Props {
    game: number
    table: EventTable | undefined
    eventId: string | undefined
    tableId: string | undefined
    first: Identity | undefined
    confirmed: Identity | undefined
    winner: string
    busy: boolean
    submitting: boolean
    loadingTable: boolean
    submitWinner: () => void
    loadTable: () => void
  }

  let {
    table,
    game,
    eventId,
    tableId,
    first,
    confirmed,
    winner = $bindable(),
    busy,
    submitting,
    loadingTable,
    submitWinner,
    loadTable,
  }: Props = $props()
</script>

{#if table}
  <section class="stack">
    <h2>{table.name}　第{table.round}回戦 第{table.table}卓 {table.role}</h2>
    {#if table.target > 1}
      <strong>
        第{game + 1}局 ・ {table.target}本先取　{table.players
          .map((p) => table.games.filter((g) => g.winner === p.id).length)
          .join(' – ')}
      </strong>
      {#if !table.winner && table.games.length !== game}
        <a href={'#/math/live/' + eventId + '/' + tableId + '/' + table.games.length}>
          第{table.games.length + 1}局を記録
        </a>
      {/if}
    {/if}
    {#if table.winner}
      <p role="status">
        大会結果は登録済みです。{confirmed
          ? '勝者　' + confirmed.name + '（@' + confirmed.handle + '）'
          : ''}
      </p>
      {#if first && table.winner !== first.id}
        <small class="warning">大会結果と数譜の1位が異なります。</small>
      {/if}
    {:else if table.games[game]}<p role="status">第{game + 1}局を登録しました。</p>
    {:else if table.host}
      <label class="field">
        勝者<select bind:value={winner} disabled={submitting}>
          <option value="">勝者を選択</option>
          {#each table.players as p}<option value={p.id}>{p.name} (@{p.handle})</option>{/each}
        </select>
      </label>
      {#if first}
        <div class="row">
          <span>数譜の1位　{first.name}（@{first.handle}）</span>
          <button
            class="link"
            disabled={submitting || winner === first.id}
            onclick={() => (winner = first?.id || '')}
          >
            1位を選ぶ
          </button>
        </div>
        {#if winner && winner !== first.id}
          <small class="warning" role="status">
            選択した勝者と数譜の1位が異なります。結果を確認してください。
          </small>
        {/if}
      {/if}
    {:else}<small class="muted">結果は大会の主催者が登録します。</small>{/if}
    <div class="row">
      {#if table.host && !table.winner}
        <button
          disabled={!winner || busy || submitting || loadingTable || !$online || $me.guest}
          onclick={submitWinner}
        >
          大会に結果を登録
        </button>
      {/if}
      {#if submitting}
        <small role="status">結果を登録しています…</small>
      {:else}
        <a href={'#/events/' + eventId}>大会に戻る</a>
        {#if !table.host && !table.winner && $online}
          <button class="link" disabled={loadingTable} onclick={loadTable}>大会結果を確認</button>
        {/if}
      {/if}
    </div>
  </section>
{:else if eventId && tableId}
  <div class="row">
    {#if !$online}<small>通信が戻ると大会の情報を取得します。</small>
    {:else if loadingTable}<small>大会の卓を確認しています。</small>
    {:else}<button onclick={loadTable}>大会の卓を再読み込み</button>{/if}
    <a href={'#/events/' + eventId}>大会に戻る</a>
  </div>
{/if}
