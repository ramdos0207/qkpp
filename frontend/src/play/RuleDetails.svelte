<script lang="ts">
  import type { Settings } from '../rules/types'
  import RuleGuide from './RuleGuide.svelte'

  interface Props {
    settings: Settings
  }

  let { settings }: Props = $props()
  let open = $state(false)
</script>

<div class="row">
  <button type="button" class="link" aria-haspopup="dialog" onclick={() => (open = true)}>
    ルールの詳細
  </button>
</div>
{#if open}
  <RuleGuide {settings} close={() => (open = false)} />
{/if}
