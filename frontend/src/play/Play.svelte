<script lang="ts">
  import { route } from '../app'
  import Lobby from './Lobby.svelte'
  import Table from './Table.svelte'
</script>

{#if $route[0] === 'play'}
  <Lobby />
{:else}
  {#key $route.join('/')}
    <Table
      mode={$route[0]}
      id={$route[1]}
      secret={($route[0] === 'replay' ? $route[3] : $route[2]) || ''}
    />
  {/key}
{/if}
