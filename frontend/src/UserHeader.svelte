<script lang="ts">
  import { me } from './app'
  import { userTabs } from './destinations'
  import { features } from './features'

  export let active: string
  export let mine = true
  $: showTabs = mine && !$me.guest
</script>

<div class="spread">
  <h1>{mine ? 'ユーザー' : 'プロフィール'}</h1>
  {#if !showTabs}
    <div class="row">
      <a href="#/user/search">ユーザーを探す</a>
      {#if features.clubs}<a href="#/clubs">クラブ</a>{/if}
    </div>
  {/if}
</div>
{#if showTabs}
  <nav class="tabs" aria-label="ユーザー">
    {#each userTabs($me.admin) as tab}
      <a
        href={'#/' + tab.path}
        class:active={active === tab.path}
        aria-current={active === tab.path ? 'page' : undefined}
      >
        {tab.name}
      </a>
    {/each}
  </nav>
{/if}
