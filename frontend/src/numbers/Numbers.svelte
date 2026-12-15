<script lang="ts">
  import { route } from '../app'
  import Lookup from './Lookup.svelte'
  import Live from './Live.svelte'
  import Import from './Import.svelte'
  import Mirror from './Mirror.svelte'
  import Hub from './Hub.svelte'
  import Editor from './Editor.svelte'
  import Drill from './Drill.svelte'
  import Recall from './Recall.svelte'
  import Tutorial from './Tutorial.svelte'
  import Race from './Race.svelte'
  import Puzzle from './Puzzle.svelte'
  import Puzzles from './Puzzles.svelte'
  $: page = $route[1] || ''
</script>

{#if $route[0] === 'learn'}
  <div class="page">
    <h1>学習</h1>
    <nav class="tabs" aria-label="学習">
      <a class:active={!page} href="#/learn">今日</a>
      <a class:active={page === 'tutorial'} href="#/learn/tutorial">はじめる</a>
      <a class:active={page === 'puzzles' || page === 'review'} href="#/learn/puzzles">解く</a>
      <a class:active={page === 'editor'} href="#/learn/editor">作る</a>
      <a
        class:active={['solo', 'daily', 'time', 'drill', 'recall'].includes(page)}
        href="#/learn/solo"
      >
        ひとりで遊ぶ
      </a>
    </nav>
    {#key $route.join('/')}
      {#if page === 'tutorial'}<Tutorial />
      {:else if page === 'editor'}<Editor />
      {:else if page === 'drill'}<Drill />
      {:else if page === 'recall'}<Recall />
      {:else if page === 'time' || page === 'daily'}<Race />
      {:else if page === 'puzzles' || page === 'review'}
        {#if $route[2]}<Puzzle />{:else}<Puzzles />{/if}
      {:else}<Hub />{/if}
    {/key}
  </div>
{:else if $route[1] === 'mirror'}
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
