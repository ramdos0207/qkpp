<script lang="ts">
  import { recordedScore, type LiveSheet } from './live-trick'
  import SheetStudy from './SheetStudy.svelte'
  import { leaveSheet, returnToSheet, type SheetSelection } from './sheet-navigation'
  export let sheet: LiveSheet
  export let title: string
  export let path: string
  const arrival = returnToSheet(path, sheet.text, sheet.names)
  const original = sheet.text
  let open = !!arrival
  let started = false
  function remember(selection: SheetSelection) {
    leaveSheet(path, sheet.text, sheet.names, selection)
  }
  function review({ log, names, hands }: LiveSheet) {
    try {
      return { score: recordedScore(log, names, hands) }
    } catch (e) {
      return { error: (e as Error).message }
    }
  }
  // Toggling the panel closed should keep partially entered hands.
  $: if (open) started = true
  $: result = started ? review(sheet) : undefined
</script>

<details bind:open>
  <summary>数譜から復習・検討</summary>
  {#if result}
    <div class="body">
      {#if result.score}
        {#key result.score}
          <SheetStudy
            score={result.score}
            text={sheet.text}
            {title}
            resume={sheet.text === original ? arrival : undefined}
            {remember}
          />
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
