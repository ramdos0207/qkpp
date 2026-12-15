<script lang="ts">
  import { route } from '../app'
  import Lookup from './Lookup.svelte'
  import Live from './Live.svelte'
  import Import from './Import.svelte'
  import Mirror from './Mirror.svelte'
</script>

{#if $route[1] === 'mirror'}
  <Mirror />
{:else}
  <div class="page">
    <h1>素数判定</h1>
    <nav class="tabs" aria-label="素数判定">
      <a class:active={!$route[1] || $route[1] === 'lookup'} href="#/math">調べる</a>
      <a class:active={$route[1] === 'live'} href="#/math/live">対局支援</a>
      <a class:active={$route[1] === 'import'} href="#/math/import">取り込む</a>
    </nav>
    {#if $route[1] === 'live'}
      <Live />
    {:else if $route[1] === 'import'}
      <Import />
    {:else}<Lookup />{/if}
  </div>
{/if}
