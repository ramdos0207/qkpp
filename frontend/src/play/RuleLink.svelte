<script lang="ts">
  import { openRuleEditor } from '../rules/launch'
  import { openPlay } from './launch'
  import { notable } from './guide'
  import RuleGuide from './RuleGuide.svelte'
  import type { Room } from './api'

  interface Props {
    room: Room
    reuse?: boolean
    pause?: () => void
    compact?: boolean
  }

  let { room, reuse = false, pause = () => {}, compact = false }: Props = $props()
  let open = $state(false)
  const settings = $derived(room.config.settings)
  const labels = $derived(room.official || compact ? [] : notable(settings))
</script>

<button
  class="link view"
  title="ルールを確認"
  onclick={() => {
    pause()
    open = true
  }}
>
  {#if labels.length}
    <span>{labels.slice(0, 2).join('・')}</span>{#if labels.length > 2}ほか{/if}
  {:else}
    {reuse ? 'ルールを確認・再利用' : 'ルールを確認'}
  {/if}
</button>
{#if open}
  <RuleGuide
    {settings}
    timed={room.phase === 'playing' && room.me !== null && !!room.timer?.deadline}
    close={() => (open = false)}
  >
    {#if reuse}
      <div class="row">
        <button
          class="primary"
          onclick={() => openPlay($state.snapshot(settings), room.label, room.players.length)}
        >
          このルールで対局
        </button>
        <button
          onclick={() =>
            openRuleEditor($state.snapshot(settings), 'edit', room.label, room.players.length)}
        >
          複製して編集
        </button>
      </div>
    {/if}
  </RuleGuide>
{/if}

<style>
  button.view {
    min-width: 0;
    max-width: 100%;
  }
  .view span {
    max-width: 20em;
    white-space: nowrap;
    text-overflow: ellipsis;
    overflow: hidden;
  }
</style>
