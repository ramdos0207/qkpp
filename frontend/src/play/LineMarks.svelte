<script lang="ts">
  import { online, toast, me } from '../app'
  import { lineText, writeNote, type Note } from './notes'
  import type { Action } from '../rules/types'

  export let id: string
  export let index: number
  export let note: Note | undefined
  export let line: Action[] = []
  export let disabled: boolean
  export let restore: (line: Action[]) => void
  let saving = false
  $: stored = note?.lines ?? []
  $: same = stored.findIndex((row) => JSON.stringify(row) === JSON.stringify(line))
  $: blocked = disabled || saving || !$online
  async function change(removeLine?: number) {
    if (blocked) return
    if (
      removeLine !== undefined &&
      !confirm('この手順をしおりから外しますか？　ほかの手順やメモは残ります。')
    )
      return
    const entry: Note = note ?? { id, index, memo: '', state: 'later', at: 0, game: null }
    saving = true
    try {
      await writeNote(
        entry,
        entry.state,
        entry.memo,
        removeLine !== undefined ? { removeLine } : { line },
      )
      toast(
        removeLine !== undefined
          ? '手順を外しました。'
          : 'しおりに保存しました。局後検討でこの手順を開けます。',
      )
    } catch (e) {
      toast((e as Error).message, true)
    } finally {
      saving = false
    }
  }
</script>

{#if line.length || stored.length}
  <div class="lines">
    {#if line.length}
      <div class="row">
        <button disabled={blocked || same >= 0 || stored.length >= 4} on:click={() => change()}>
          {same >= 0 ? 'しおりに保存済み' : 'この手順をしおりに保存'}
        </button>
        <small class="muted">
          本人のみ ・ {stored.length} / 4件{$me.guest ? ' ・ 本日限り' : ''}
        </small>
      </div>
    {/if}
    {#if stored.length}
      <b>しおりの手順</b>
      {#each stored as actions, i}
        <div class="saved">
          <button
            class="link"
            disabled={blocked || i === same}
            on:click={() => restore(actions)}
            aria-label={'しおりの手順' + (i + 1) + 'を開く'}
          >
            {i === same ? '表示中' : '開く'}
          </button>
          <span class="scroll num">{actions.length}手　{lineText(actions)}</span>
          <button
            class="link"
            aria-label={'しおりの手順' + (i + 1) + 'を外す'}
            disabled={blocked}
            on:click={() => change(i)}
          >
            外す
          </button>
        </div>
      {/each}
    {/if}
  </div>
{/if}

<style>
  .lines {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 8px;
    font-size: var(--sm);
  }
  .saved {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: center;
    gap: 12px;
    background: var(--surface);
    padding-inline: 8px;
  }
  button {
    font-size: inherit;
    min-height: 36px;
  }
  .scroll {
    white-space: nowrap;
  }
</style>
