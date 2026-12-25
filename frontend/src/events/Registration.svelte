<script lang="ts">
  import { me, type Identity } from '../app'
  import { query } from '../query'
  import type { Change, EventDetail } from './model'
  import Lineup from './Lineup.svelte'
  interface Props {
    event: EventDetail
    saving: boolean
    change: Change
  }

  let { event, saving, change }: Props = $props()

  const clubs = query<{ id: string; name: string; owner: Identity }[]>('clubs.list')
  let selected = $state('')
  const managed = $derived(($clubs.data || []).filter((c) => c.owner.id === $me.id))
  $effect(() => {
    if (!managed.some((c) => c.id === selected)) selected = managed[0]?.id || ''
  })
  const existing = $derived(event.teams.find((t) => t.id === selected))
</script>

{#if $clubs.error}
  <p class="error" role="alert">{$clubs.error}</p>
{:else if $clubs.data}
  {#if managed.length}
    <section class="stack">
      <h2>出場順の登録</h2>
      <label class="field">
        出場クラブ<select bind:value={selected}>
          {#each managed as c (c.id)}<option value={c.id}>{c.name}</option>{/each}
        </select>
      </label>
      {#if selected}
        {#key selected + (existing?.version || '')}
          <Lineup club={selected} {existing} {event} {saving} {change} />
        {/key}
      {/if}
    </section>
  {:else if !event.joined}
    <p>出場登録は<a href="#/clubs">クラブ</a>の管理者が行います。</p>
  {/if}
{/if}

<style>
  label {
    max-width: 480px;
  }
</style>
