<script lang="ts">
  import { cardsOnly } from './mode'
  import { prefs } from '../app'
  import type { Active } from './api'
  import { clockText, renderBase } from './draft'

  export let room: Active
  export let now: number
  export let syncing: boolean
  export let brief = false

  $: view = room.view
  $: settings = room.config.settings
  $: field = view.field
  $: mine = room.me === view.turn
  $: left = room.timer?.deadline ? room.timer.deadline - Math.max(room.timer.since, now) : null
</script>

<div class="line">
  {#if syncing}
    <b>最新の局面を確認中</b>
  {:else if room.paused}
    <b>休止中</b>
  {:else}
    <b class:status-dot={mine}>{mine ? '自分' : '相手'}の手番</b>
    <div class="scroll num">
      {#if field}
        場 <b>
          {cardsOnly(settings)
            ? field.cards.map((c) => c[0]).join('')
            : renderBase(field.value, settings.base)}
        </b>
        {#if $prefs.smartHints}（{field.cards.length}枚）{/if}
      {:else}
        {brief ? '場なし' : '場は空です'}
      {/if}
      {#if view.revolution}　革命中{/if}
    </div>
    {#if $prefs.liveClock && left !== null}
      <b class="num" class:error={mine && left <= 10000}>{clockText(left)}</b>
    {/if}
  {/if}
</div>

<style>
  .line {
    display: flex;
    align-items: center;
    gap: 12px;
    font-size: var(--sm);
  }
  .line > b {
    flex: none;
  }
  .scroll {
    flex: 1;
  }
</style>
