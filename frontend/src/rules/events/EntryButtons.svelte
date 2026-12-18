<script lang="ts">
  import { ArrowDown, ArrowUp, X } from 'lucide-svelte'

  export let label: string
  export let index: number
  export let count: number
  export let move: (to: number) => void
</script>

<div class="row">
  <button
    class="icon"
    aria-label={label + 'を上へ'}
    disabled={!index}
    on:click={() => move(index - 1)}
  >
    <ArrowUp size={16} />
  </button>
  <button
    class="icon"
    aria-label={label + 'を下へ'}
    disabled={index === count - 1}
    on:click={() => move(index + 1)}
  >
    <ArrowDown size={16} />
  </button>
  <button class="icon" aria-label={label + 'を外す'} on:click={() => move(-1)}>
    <X size={16} />
  </button>
</div>
