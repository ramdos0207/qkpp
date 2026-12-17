<script lang="ts">
  import type { Settings } from '../rules/types'
  import RuleGuide from './RuleGuide.svelte'

  export let settings: Settings
  let open = false
</script>

<div class="row">
  <button type="button" class="link" aria-haspopup="dialog" on:click={() => (open = true)}>
    ルールの詳細
  </button>
</div>
{#if open}
  <RuleGuide {settings} close={() => (open = false)} />
{/if}
