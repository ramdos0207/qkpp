<script lang="ts">
  import { untrack } from 'svelte'
  import { hasRule } from '../rules/types'
  import type { Room, Send } from './api'
  interface Props {
    room: Room
    busy: boolean
    send: Send
  }

  let { room, busy, send }: Props = $props()

  // Waiting recreates this panel for every change to the seats or settings.
  const revision = untrack(() => room.setupRevision)
  const original = untrack(() => room.config.first)
  let chosen = $state(original)
  let open = $state(false)
  const fallback = $derived(hasRule(room.config.settings, 'diamondStart'))
  const name = $derived(original === null ? 'ランダム' : room.players[original]?.name)
  const last = $derived(room.previous.at(-1))
  const reset = $derived(room.players.some((p) => p.uid !== room.host && !p.level && p.ready))
  async function save() {
    if (busy || chosen === original || revision !== room.setupRevision) return
    if (
      await send('config', {
        keepPreset: !!room.eventPreset,
        config: { ...room.config, first: chosen },
        setupRevision: revision,
      })
    )
      open = false
  }
</script>

<details bind:open>
  <summary>
    先手を選ぶ　<small class="muted">
      {fallback ? 'ダイヤの3を優先' : name}
    </small>
  </summary>
  {#if open}
    <form
      class="stack"
      onsubmit={(event) => {
        event.preventDefault()
        save()
      }}
    >
      <label class="field">
        <span class:sr-only={!fallback}>
          {fallback ? 'ダイヤの3がないときの先手' : '最初に出す人'}
        </span>
        <select bind:value={chosen}>
          <option value={null}>ランダム</option>
          {#each room.players as p, i}
            <option value={i}>{i + 1}席　{p.name}</option>
          {/each}
        </select>
      </label>
      {#if original !== null || last !== undefined}
        <div class="row">
          {#if original !== null}
            <button type="button" onclick={() => (chosen = (original + 1) % room.players.length)}>
              今の指定の次の席
            </button>
          {/if}
          {#if last !== undefined}
            <button type="button" onclick={() => (chosen = room.previous[0])}>前局の1位</button>
            <button type="button" onclick={() => (chosen = last!)}>前局の最下位</button>
          {/if}
        </div>
      {/if}
      <div class="spread">
        {#if reset}
          <small class="muted">変更すると、ほかの参加者の準備を解除します。</small>
        {/if}
        <button class="submit" disabled={busy || chosen === original}>先手を変更</button>
      </div>
    </form>
  {/if}
</details>

<style>
  details {
    font-size: var(--sm);
  }
  .stack {
    gap: 12px;
    padding: 16px;
    background: var(--surface);
    border-radius: var(--radius);
  }
  .row button {
    font-size: var(--sm);
    padding: 4px 8px;
    min-height: 36px;
  }
  .submit {
    margin-left: auto;
  }
</style>
