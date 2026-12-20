<script lang="ts">
  import { route } from '../app'
  import { mathTabs } from '../destinations'
  import Lookup from './Lookup.svelte'
  import Live from './Live.svelte'
  import Records from './Records.svelte'
  import Mirror from './Mirror.svelte'
  import Hub from './Hub.svelte'
  import Editor from './Editor.svelte'
  import Drill from './Drill.svelte'
  import Families from './Families.svelte'
  import Revisit from '../revisit/Revisit.svelte'
  import Planner from '../plans/Planner.svelte'
  import Arrange from './Arrange.svelte'
  import Recall from './Recall.svelte'
  import Tutorial from './Tutorial.svelte'
  import Race from './Race.svelte'
  import Puzzle from './Puzzle.svelte'
  import Puzzles from './Puzzles.svelte'
  let analyzing = false
  $: page = $route[1] || ''
  // Old notifications and book entries can still point to a saved record.
  $: records = page === 'records' || (page === 'import' && !!$route[2])
  $: mathPath = records || page === 'live' ? 'math/live' : page === 'hand' ? 'math/hand' : 'math'
  $: playing =
    (page === 'editor' && analyzing) ||
    [
      'tutorial',
      'daily',
      'time',
      'recall',
      'drill',
      'families',
      'arrange',
      'plan',
      'revisit',
    ].includes(page) ||
    (['puzzles', 'review'].includes(page) && !!$route[2])
</script>

{#if $route[0] === 'learn'}
  <div class="page" class:playing>
    {#if page}
      <h1 class:sr-only={playing}>学習</h1>
    {/if}
    {#key $route.join('/')}
      {#if page === 'tutorial'}<Tutorial />
      {:else if page === 'editor'}<Editor bind:analyzing />
      {:else if page === 'drill'}<Drill />
      {:else if page === 'families'}<Families />
      {:else if page === 'revisit'}<Revisit />
      {:else if page === 'plan'}<Planner />
      {:else if page === 'arrange'}<Arrange />
      {:else if page === 'recall'}<Recall />
      {:else if page === 'time' || page === 'daily'}<Race />
      {:else if page === 'puzzles' || page === 'review'}
        {#if $route[2]}<Puzzle />{:else}<Puzzles />{/if}
      {:else}<Hub />{/if}
    {/key}
    {#if page}
      <a href="#/learn">今日の学習へ</a>
    {/if}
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
    {:else if records}
      <Records />
    {:else}<Lookup />{/if}
  </div>
{/if}

<style>
  .playing {
    gap: 12px;
  }
  .page > a {
    align-self: flex-start;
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
