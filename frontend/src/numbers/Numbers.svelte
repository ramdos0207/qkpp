<script lang="ts">
  import { route } from '../app'
  import { mathTabs } from '../destinations'
  import { raceModes } from './learn'
  import Lookup from './Lookup.svelte'
  import Live from './Live.svelte'
  import Mirror from './Mirror.svelte'
  import Hub from './Hub.svelte'
  import Editor from './Editor.svelte'
  import Tutorial from './Tutorial.svelte'
  import Race from './Race.svelte'
  import Puzzle from './Puzzle.svelte'
  import Puzzles from './Puzzles.svelte'
  let analyzing = $state(false)
  const page = $derived($route[1] || '')
  const race = $derived(raceModes.find((mode) => mode.path === page))
  const mathPath = $derived(page === 'live' ? 'math/live' : page === 'hand' ? 'math/hand' : 'math')
  const playing = $derived(
    (page === 'editor' && analyzing) ||
      page === 'tutorial' ||
      !!race ||
      (page === 'puzzles' && !!$route[2]),
  )
</script>

{#if $route[0] === 'learn'}
  <div class="page" class:playing>
    {#if page}
      <h1 class:sr-only={playing}>{page === 'solo' ? '一人で遊ぶ' : '学習'}</h1>
    {/if}
    {#key $route.join('/')}
      {#if page === 'tutorial'}<Tutorial />
      {:else if page === 'editor'}<Editor bind:analyzing />
      {:else if race}<Race mode={race} />
      {:else if page === 'puzzles'}
        {#if $route[2]}<Puzzle />{:else}<Puzzles />{/if}
      {:else}<Hub />{/if}
    {/key}
  </div>
{:else if $route[1] === 'mirror'}
  {#key $route.join('/')}<Mirror />{/key}
{:else}
  <div class="page">
    <h1>素数判定</h1>
    <nav class="tabs" aria-label="素数判定">
      {#each mathTabs as tab}
        <a
          class:active={tab.path === mathPath}
          aria-current={tab.path === mathPath ? 'page' : undefined}
          href={'#/' + tab.path}
        >
          {tab.name}
        </a>
      {/each}
    </nav>
    {#if $route[1] === 'live'}
      {#key $route.join('/')}<Live />{/key}
    {:else}<Lookup />{/if}
  </div>
{/if}

<style>
  .playing {
    gap: 12px;
  }
  .playing :global(.stack:not(.panel)) {
    gap: 12px;
  }
  @media (max-width: 767px) {
    .playing :global(.stack:not(.panel)) {
      gap: 8px;
    }
  }
</style>
