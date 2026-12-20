<script lang="ts">
  import { online } from '../app'
  import { botLabel, profiles, publicBots, type PublishedBot } from './bots'

  export let label = '対局するbot'
  export let value: string
  export let target: string | null
  export let standard = true
  export let showRating = true
  export let ranked = false
  export let edit = false
  export let disabled = false
  export let refresh = 0
  let list: PublishedBot[] | undefined
  let error = ''
  let request = 0
  $: if ($online && !ranked) void load(refresh)
  $: matches = (list ?? []).filter((b) => b.botTarget === target)
  $: if (
    (ranked || list !== undefined) &&
    !(standard ? profiles.some((p) => p.id === value) : value === 'auto') &&
    (ranked || (!(edit && value === 'custom') && !matches.some((b) => b.id === value)))
  )
    value = standard ? 'easy' : 'auto'

  async function load(_refresh: number) {
    const current = ++request
    try {
      const bots = await publicBots()
      if (current === request) {
        list = bots
        error = ''
      }
    } catch (e) {
      error = (e as Error).message
    }
  }
</script>

<select aria-label={label} bind:value {disabled}>
  {#if standard}
    <optgroup label="公式bot">
      {#each profiles as bot}
        <option value={bot.id}>{botLabel(bot.name, bot.level, showRating ? target : null)}</option>
      {/each}
    </optgroup>
  {:else}
    <option value="auto">自動選択</option>
  {/if}
  {#if !ranked && matches.length}
    <optgroup label="公開bot">
      {#each matches as bot}
        <option value={bot.id}>{bot.name}（{bot.author}）v{bot.version}</option>
      {/each}
    </optgroup>
  {/if}
  {#if edit && !ranked}<option value="custom">自作botを編集</option>{/if}
</select>
{#if error && !ranked}
  <small class="error">{error}</small>
  <button type="button" on:click={() => load(refresh)}>公開botを再読み込み</button>
{/if}

<style>
  select {
    width: auto;
    min-width: 0;
    max-width: min(100%, 20rem);
    text-overflow: ellipsis;
  }
</style>
