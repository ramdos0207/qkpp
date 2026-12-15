<script lang="ts">
  import { openRuleEditor } from '../rules/launch'
  import { openPlay } from './launch'
  import { notable } from './guide'
  import RuleGuide from './RuleGuide.svelte'
  import type { Room } from './api'

  export let room: Room
  export let reuse = false
  export let pause = () => {}
  export let compact = false
  let open = false
  $: settings = room.config.settings
  $: labels = room.official || compact ? [] : notable(settings)
</script>

<button
  class="link view"
  title="ルールを確認"
  on:click={() => {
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
          on:click={() => openPlay(settings, room.label, room.players.length)}
        >
          このルールで対局
        </button>
        <button on:click={() => openRuleEditor(settings, 'edit', room.label, room.players.length)}>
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
