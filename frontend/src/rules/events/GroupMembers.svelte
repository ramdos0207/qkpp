<script lang="ts">
  import { Plus } from '@lucide/svelte'
  import EntryButtons from './EntryButtons.svelte'
  import type { Data, Editor } from './preset-editor'

  interface Props {
    group: Data
    preset: Data
    editor: Editor
  }

  let { group, preset, editor }: Props = $props()
</script>

{#each ['actions', 'displays'] as key}
  {@const items = preset[key] as Data[]}
  {@const members = (group[key] ?? []) as string[]}
  {@const title = key === 'actions' ? '操作' : '表示'}
  <section class="stack">
    <h3>{title}の順序</h3>
    {#each members as id, i}
      {@const label = items.find((x) => x.id === id)?.label}
      <div class="spread">
        <span>
          {#if typeof label === 'string' && label && label !== id}
            {label} <small class="muted">{id}</small>
          {:else}
            {id}
          {/if}
        </span>
        <EntryButtons
          label={title + ' ' + id}
          index={i}
          count={members.length}
          move={(to) => editor.move(members, i, to)}
        />
      </div>
    {/each}
    <div class="row">
      {#each items.filter((item) => !members.includes(item.id)) as item}
        <button onclick={() => editor.set(group, key, [...members, item.id])}>
          <Plus size={16} />{typeof item.label === 'string' ? item.label : item.id}
          {#if typeof item.label === 'string' && item.label !== item.id}<small>
              {item.id}
            </small>{/if}
        </button>
      {/each}
    </div>
    {#if !items.length}<small class="muted">先に{title}を追加してください。</small>{/if}
  </section>
{/each}

<style>
  section {
    gap: 8px;
  }
  .spread {
    border-bottom: 2px solid var(--line);
    padding-bottom: 8px;
  }
</style>
