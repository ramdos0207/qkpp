<script lang="ts">
  import type { Scenario } from './samples'
  export let row: Pick<Scenario, 'turn' | 'fieldSeat'>
  export let players: number
  export let field: string
  $: turn = row.turn ?? 0
  $: seat = row.fieldSeat ?? (turn === 0 ? 1 : 0)
  function chooseTurn(next: number) {
    row.turn = next
    if (row.fieldSeat === next) row.fieldSeat = undefined
  }
</script>

<div class="form-grid">
  <label class="field">
    手番の席
    <select value={turn} on:change={(e) => chooseTurn(Number(e.currentTarget.value))}>
      {#each Array(players) as _, i}<option value={i}>席{i + 1}</option>{/each}
    </select>
  </label>
  {#if field.trim()}
    <label class="field">
      場に出した席
      <select value={seat} on:change={(e) => (row.fieldSeat = Number(e.currentTarget.value))}>
        {#each Array(players) as _, i}
          {#if i !== turn}<option value={i}>席{i + 1}</option>{/if}
        {/each}
      </select>
    </label>
  {/if}
</div>
{#if turn >= players || (field.trim() && seat >= players)}
  <small class="error">人数に合わせて席を選び直してください。</small>
{/if}
