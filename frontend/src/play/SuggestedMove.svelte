<script lang="ts">
  import Played from './Played.svelte'
  import type { Candidate } from '../rules/types'
  import { renderBase } from './draft'

  export let candidate: Candidate
  export let classic: boolean
  export let base: number
  export let pause: () => void
  export let inspect: (value: string) => void

  $: value = classic ? '' : renderBase(candidate.value, base)
</script>

<details
  on:toggle={(e) => {
    if (e.currentTarget.open) pause()
  }}
>
  <summary class="num scroll">
    {candidate.text}
    {#if value && value !== candidate.text}
      <small>（{value}）</small>
    {/if}
  </summary>
  <Played action={candidate.action} {classic} {base} />
  {#if value && value !== 'X'}
    <button class="link" on:click={() => inspect(candidate.value)}>数の性質を見る</button>
  {/if}
  <slot />
</details>

<style>
  summary {
    list-style-position: inside;
    padding-block: 4px;
  }
  summary small {
    font-weight: 400;
  }
  summary:focus-visible {
    outline-offset: -2px;
  }
  button.link {
    min-height: 32px;
  }
</style>
