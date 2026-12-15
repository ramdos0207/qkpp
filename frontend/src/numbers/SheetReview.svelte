<script lang="ts">
  import { readScore } from './sheet'
  import SheetStudy from './SheetStudy.svelte'
  import type { Sheet } from './board'
  import { leaveSheet, returnToSheet, type SheetSelection } from './sheet-navigation'
  export let text: string
  export let title = ''
  export let participant: string | null = null
  export let names: string[] = []
  export let source: Sheet | undefined = undefined
  export let correct: ((line: number) => void) | undefined = undefined
  export let label = '数譜から復習・検討'
  export let path = ''
  const arrival = returnToSheet(path, text, names)
  const original = text
  let open = !!arrival
  let started = false
  function remember(selection: SheetSelection) {
    leaveSheet(path, text, names, selection)
  }

  function parse(source: string, seats: string[]) {
    try {
      return { score: readScore(source, seats), text: source }
    } catch (e) {
      const error = (e as Error).message
      const line = Number(error.match(/^(\d+)行目/)?.[1]) || 0
      // Never accept just the D(...) part of a malformed declaration.
      // Re-read complete lines, leaving the source untouched for correction.
      if (line > 1) {
        const text = source
          .split('\n')
          .slice(0, line - 1)
          .join('\n')
        try {
          return { error, line, score: readScore(text, seats), text }
        } catch {}
      }
      return { error, line }
    }
  }
  // Wait for the reader to open this panel, particularly while a long sheet
  // is being typed. Toggling it closed should keep partially entered hands.
  $: if (open) started = true
  $: seats = JSON.stringify(names)
  $: result = started ? parse(text, JSON.parse(seats)) : undefined
</script>

<details bind:open>
  <summary>{label}</summary>
  {#if result}
    <div class="body">
      {#if result.error}
        <p role="alert" class="error">{result.error}</p>
        {#if correct && result.line}<button
            class="link"
            on:click={() => correct?.(result?.line || 0)}
          >
            {result.line}行目を直す
          </button>{/if}
        {#if result.score}<p class="warning">
            この行の前までを抜き出しました。以下の検討・保存には続きが含まれません。
          </p>{/if}
      {/if}
      {#if result.score}
        {#key result.score}
          <SheetStudy
            score={result.score}
            text={result.text}
            title={title + (result.error ? ' 抜粋' : '')}
            source={result.error ? undefined : source}
            {participant}
            resume={text === original ? arrival : undefined}
            {remember}
            {correct}
          />
        {/key}
      {/if}
    </div>
  {/if}
</details>

<style>
  .body {
    padding-top: 12px;
  }
</style>
