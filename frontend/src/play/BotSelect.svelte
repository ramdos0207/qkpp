<script lang="ts">
  import { online } from '../app'
  import { botLabel, profiles, publicBots, type PublishedBot } from './bots'

  interface Props {
    label?: string
    value: string
    target: string | null
    standard?: boolean
    showRating?: boolean
    ranked?: boolean
    edit?: boolean
    disabled?: boolean
    refresh?: number
  }

  let {
    label = '対局するbot',
    value = $bindable(),
    target,
    standard = true,
    showRating = true,
    ranked = false,
    edit = false,
    disabled = false,
    refresh = 0,
  }: Props = $props()
  let list = $state<PublishedBot[]>()
  let error = $state('')
  let request = 0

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
  $effect(() => {
    if ($online && !ranked) void load(refresh)
  })
  const matches = $derived((list ?? []).filter((b) => b.botTarget === target))
  $effect(() => {
    if (
      (ranked || list !== undefined) &&
      !(standard ? profiles.some((p) => p.id === value) : value === 'auto') &&
      (ranked || (!(edit && value === 'custom') && !matches.some((b) => b.id === value)))
    )
      value = standard ? 'easy' : 'auto'
  })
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
  <button type="button" onclick={() => load(refresh)}>公開botを再読み込み</button>
{/if}

<style>
  select {
    width: auto;
    min-width: 0;
    max-width: min(100%, 20rem);
    text-overflow: ellipsis;
  }
</style>
