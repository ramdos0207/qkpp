<script lang="ts">
  import { ArrowDown, ArrowUp, X } from '@lucide/svelte'

  interface Props {
    label: string
    index: number
    count: number
    move: (to: number) => void
  }

  let { label, index, count, move }: Props = $props()
</script>

<div class="row">
  <button
    class="icon"
    aria-label={label + 'を上へ'}
    disabled={!index}
    onclick={() => move(index - 1)}
  >
    <ArrowUp size={16} />
  </button>
  <button
    class="icon"
    aria-label={label + 'を下へ'}
    disabled={index === count - 1}
    onclick={() => move(index + 1)}
  >
    <ArrowDown size={16} />
  </button>
  <button class="icon" aria-label={label + 'を外す'} onclick={() => move(-1)}>
    <X size={16} />
  </button>
</div>
