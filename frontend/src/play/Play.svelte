<script lang="ts">
  import { route } from '../app'
  import { streamSettings } from './broadcast'
  import Lobby from './Lobby.svelte'
  import Table from './Table.svelte'
</script>

{#if $route[0] === 'play'}
  {#key $route[1]}
    <Lobby templatePage={$route[1] === 'templates'} />
  {/key}
{:else}
  {#key $route.join('/')}
    <Table
      mode={$route[0]}
      id={$route[1]}
      secret={$route[0] === 'overlay'
        ? streamSettings($route.slice(2)).key
        : ($route[0] === 'replay' ? $route[$route[3] === 'hand' ? 4 : 3] : $route[2]) || ''}
    />
  {/key}
{/if}
