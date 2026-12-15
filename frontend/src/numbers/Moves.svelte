<script lang="ts">
  import { numberInfo } from '../app'
  import type { MoveRecord } from '../rules/types'
  import { moveName } from './learn'
  import { sequence } from './notation'

  export let moves: MoveRecord[]
  export let label: string
  export let inspect = false
  export let classic = false
</script>

<div class="scroll">
  <table aria-label={label}>
    <tbody>
      {#each moves as move}
        <tr>
          <th scope="row">{move.seat ? 'CPU' : '自分'}</th>
          <td class="num" class:error={move.penalty}>
            {#if inspect && /^[0-9]+$/.test(move.value)}
              <button
                class="link num"
                class:mistake={move.penalty}
                title={move.value + 'を調べる'}
                on:click={() => numberInfo(move.value)}
              >
                {moveName(move, classic)}
              </button>
            {:else}{moveName(move, classic)}{/if}
          </td>
          <td>
            {#if move.out}上がり
            {:else if move.penalty}
              <span class="error">誤宣言</span>
              {#if move.drawn.length}<small>{sequence(move.drawn)}を引く</small>{/if}
            {:else if move.clear}場流し{/if}
          </td>
        </tr>
      {/each}
    </tbody>
  </table>
</div>

<style>
  th {
    width: 1%;
    white-space: nowrap;
  }
  td {
    font-size: var(--sm);
  }
  td:last-child {
    min-width: 4em;
  }
  small {
    display: block;
  }
  button.mistake {
    color: var(--error);
  }
</style>
