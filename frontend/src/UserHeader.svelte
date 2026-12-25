<script lang="ts">
  import { me } from './app'
  import { userTabs } from './destinations'

  interface Props {
    active: string
    mine?: boolean
  }

  let { active, mine = true }: Props = $props()
  const showTabs = $derived(mine && !$me.guest)
</script>

<div class="spread">
  <h1>{mine ? 'ユーザー' : 'プロフィール'}</h1>
  {#if !showTabs}
    <div class="row">
      <a href="#/user/search">ユーザーを探す</a>
      <a href="#/clubs">クラブ</a>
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
