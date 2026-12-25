<script lang="ts">
  import { cardsOnly } from './mode'
  import { prefs } from '../app'
  import type { Active } from './api'
  import { renderBase } from './draft'

  interface Props {
    room: Active
  }

  let { room }: Props = $props()

  const view = $derived(room.view)
  const settings = $derived(room.config.settings)
  const field = $derived(view.field)
  const mine = $derived(room.me === view.turn)
</script>

<div class="line">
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
      場は空です
    {/if}
    {#if view.revolution}　革命中{/if}
  </div>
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
