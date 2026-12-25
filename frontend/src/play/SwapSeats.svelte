<script lang="ts">
  import { untrack } from 'svelte'
  import type { Room, Send } from './api'
  import { hasRule } from '../rules/types'

  interface Props {
    room: Room
    send: Send
    busy: boolean
  }

  let { room, send, busy }: Props = $props()

  let open = $state(false)
  let source = $state(untrack(() => (room.me !== null ? room.players[room.me].uid : '')))
  let destination = $state('')
  const from = $derived(room.players.findIndex((p) => p.uid === source))
  const to = $derived(room.players.findIndex((p) => p.uid === destination))
  const ready = $derived(from >= 0 && to >= 0 && from !== to)
  const opener = $derived(!hasRule(room.config.settings, 'diamondStart') ? room.config.first : null)
  async function swap() {
    if (!ready || busy) return
    if (await send('seat', { from, to })) {
      destination = ''
      open = false
    }
  }

  function seat(i: number) {
    return i + 1 + '席'
  }
</script>

<details bind:open>
  <summary>席を選んで交換</summary>
  {#if open}
    <form
      class="stack"
      onsubmit={(event) => {
        event.preventDefault()
        swap()
      }}
    >
      <div class="pair">
        <label class="field">
          交換元
          <select bind:value={source}>
            {#each room.players as p, i (p.uid)}
              <option value={p.uid}>{seat(i)}　{p.name}</option>
            {/each}
          </select>
        </label>
        <label class="field">
          交換先
          <select bind:value={destination}>
            <option value="" disabled>席を選択</option>
            {#each room.players as p, i (p.uid)}
              <option value={p.uid} disabled={i === from}>{seat(i)}　{p.name}</option>
            {/each}
          </select>
        </label>
      </div>
      {#if ready}
        <div aria-live="polite">
          <p>{room.players[from].name} → <b>{seat(to)}</b></p>
          <p>{room.players[to].name} → <b>{seat(from)}</b></p>
          {#if opener === from || opener === to}
            <p class="muted">先手は引き続き{room.players[opener].name}です。</p>
          {/if}
        </div>
      {/if}
      <div class="spread">
        <small class="muted">席を替えると、参加者の準備を取り消します。</small>
        <button disabled={busy || !ready}>交換する</button>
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
  .pair {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(192px, 100%), 1fr));
    gap: 12px;
  }
</style>
