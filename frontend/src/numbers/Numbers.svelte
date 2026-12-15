<script lang="ts">
  import { route } from '../app'
  import Lookup from './Lookup.svelte'
  import Live from './Live.svelte'
  import Import from './Import.svelte'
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
  import Workshop from './Workshop.svelte'
  import Race from './Race.svelte'
  import Puzzle from './Puzzle.svelte'
  import Puzzles from './Puzzles.svelte'
  let analyzing = false
  $: page = $route[1] || ''
  $: playing =
    (page === 'editor' && analyzing) ||
    [
      'tutorial',
      'compose',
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
    <h1 class:sr-only={playing}>学習</h1>
    <nav class="tabs" aria-label="学習">
      <a class:active={!page} href="#/learn">今日</a>
      <a class:active={page === 'tutorial' || page === 'compose'} href="#/learn/tutorial">
        はじめる
      </a>
      <a class:active={page === 'puzzles' || page === 'review'} href="#/learn/puzzles">解く</a>
      <a class:active={page === 'editor'} href="#/learn/editor">作る</a>
      <a
        class:active={[
          'solo',
          'daily',
          'time',
          'drill',
          'recall',
          'families',
          'arrange',
          'plan',
          'revisit',
        ].includes(page)}
        href="#/learn/solo"
      >
        ひとりで遊ぶ
      </a>
    </nav>
    {#key $route.join('/')}
      {#if page === 'tutorial'}<Tutorial />
      {:else if page === 'compose'}<Workshop />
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
  </div>
{:else if $route[1] === 'mirror'}
  {#key $route.join('/')}<Mirror />{/key}
{:else}
  <div class="page">
    <h1>素数判定</h1>
    <nav class="tabs" aria-label="素数判定">
      <a class:active={!$route[1] || ['lookup', 'hand', 'check'].includes($route[1])} href="#/math">
        調べる
      </a>
      <a class:active={$route[1] === 'live'} href="#/math/live">対局支援</a>
      <a class:active={$route[1] === 'import'} href="#/math/import">取り込む</a>
    </nav>
    {#if $route[1] === 'live'}
      {#key $route.join('/')}<Live />{/key}
    {:else if $route[1] === 'import'}
      <Import />
    {:else}<Lookup />{/if}
  </div>
{/if}

<style>
  .playing {
    gap: 12px;
  }
  .playing nav {
    order: 1;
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
