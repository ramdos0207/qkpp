<script lang="ts">
  import type { Room, Send } from './api'
  import { hasRule } from '../rules/types'

  export let room: Room
  export let team: boolean
  export let send: Send
  export let busy: boolean

  let open = false
  let source = room.me !== null ? room.players[room.me].uid : ''
  let destination = ''
  $: from = room.players.findIndex((p) => p.uid === source)
  $: to = room.players.findIndex((p) => p.uid === destination)
  $: ready = from >= 0 && to >= 0 && from !== to
  $: opener = !hasRule(room.config.settings, 'diamondStart') ? room.config.first : null
  async function swap() {
    if (!ready || busy) return
    if (await send('seat', { from, to })) {
      destination = ''
      open = false
    }
  }

  function seat(i: number, group: boolean) {
    return i + 1 + '席' + (group ? '・' + (i % 2 ? 'B組' : 'A組') : '')
  }
</script>

<details bind:open>
  <summary>席を選んで交換</summary>
  {#if open}
    <form class="stack" on:submit|preventDefault={swap}>
      <div class="pair">
        <label class="field">
          交換元
          <select bind:value={source}>
            {#each room.players as p, i (p.uid)}
              <option value={p.uid}>{seat(i, team)}　{p.name}</option>
            {/each}
          </select>
        </label>
        <label class="field">
          交換先
          <select bind:value={destination}>
            <option value="" disabled>席を選択</option>
            {#each room.players as p, i (p.uid)}
              <option value={p.uid} disabled={i === from}>{seat(i, team)}　{p.name}</option>
            {/each}
          </select>
        </label>
      </div>
      {#if ready}
        <div aria-live="polite">
          <p>{room.players[from].name} → <b>{seat(to, team)}</b></p>
          <p>{room.players[to].name} → <b>{seat(from, team)}</b></p>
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
