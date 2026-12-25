<script lang="ts">
  import { onMount } from 'svelte'
  import { call, go, route } from '../app'
  import { presets } from '../rules/types'
  import { titles } from '../rules/events/catalog.js'
  import type { Publication } from '../rules/events/types'
  import Editor from '../rules/events/Editor.svelte'

  const preset = $route[1] || 'standard'
  let published: Publication[] = $state([])
  let error = $state('')
  onMount(() => {
    call<(Publication & { format: string })[]>('rules.list')
      .then((rows) => (published = rows.filter((p) => p.format === 'toml')))
      .catch((e: Error) => (error = e.message))
  })
</script>

<Editor botPreset={preset}>
  {#snippet botHeader(dirty: boolean)}
    <div class="spread">
      <h1>bot編集</h1>
      <a href="#/rules">ルールとプリセット</a>
    </div>
    <label class="field">
      対象のプリセット
      <select
        value={preset}
        onchange={(e) => {
          const next = e.currentTarget.value
          if (dirty && !confirm('編集中のコードを閉じてプリセットを切り替えますか？')) {
            e.currentTarget.value = preset
            return
          }
          go('/bots/' + encodeURIComponent(next))
        }}
      >
        <optgroup label="公式プリセット">
          {#each Object.keys(presets) as id}
            <option value={id}>{titles[id as keyof typeof titles]}</option>
          {/each}
        </optgroup>
        {#if published.length}
          <optgroup label="公開プリセット">
            {#each published as item}
              {#each item.history as version}
                <option value={version.id}>{item.name}（{item.author}）v{version.version}</option>
              {/each}
            {/each}
          </optgroup>
        {/if}
        <optgroup label="作例">
          <option value="doubt">{titles.doubt}</option>
          <option value="minimal">{titles.minimal}</option>
        </optgroup>
      </select>
    </label>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
  {/snippet}
</Editor>

<style>
  .field {
    max-width: 32rem;
  }
  a {
    font-size: var(--sm);
  }
</style>
