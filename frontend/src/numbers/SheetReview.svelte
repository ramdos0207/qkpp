<script lang="ts">
  import { readScore } from './sheet'
  import SheetStudy from './SheetStudy.svelte'
  import type { Sheet } from './board'
  export let text: string
  export let title = ''
  export let names: string[] = []
  export let source: Sheet | undefined = undefined
  let open = false
  let started = false

  function parse(source: string, seats: string[]) {
    try {
      return { score: readScore(source, seats) }
    } catch (e) {
      return { error: (e as Error).message }
    }
  }
  // Wait for the reader to open this panel, particularly while a long sheet
  // is being typed. Toggling it closed should keep partially entered hands.
  $: if (open) started = true
  $: seats = JSON.stringify(names)
  $: result = started ? parse(text, JSON.parse(seats)) : undefined
</script>

<details bind:open>
  <summary>数譜から復習・検討</summary>
  {#if result}
    <div class="body">
      {#if result.score}
        {#key result.score}
          <SheetStudy score={result.score} {text} {title} {source} />
        {/key}
      {:else}
        <p role="alert" class="error">{result.error}</p>
      {/if}
    </div>
  {/if}
</details>

<style>
  .body {
    padding-top: 12px;
  }
</style>
