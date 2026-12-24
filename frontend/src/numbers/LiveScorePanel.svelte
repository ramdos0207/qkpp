<script lang="ts">
  import { download, type Setup } from './board'
  import type { LiveSheet } from './live-trick'
  import SheetReview from './SheetReview.svelte'

  export let logCount: number
  export let setup: Setup
  export let places: number[]
  export let recovered: { hands?: string[]; error?: string } | undefined
  export let remaining: string
  export let complete: boolean
  export let showDetail: boolean
  export let sheet: LiveSheet
  export let title: string
  export let path: string
  export let busy: boolean
  export let resetConfirm: boolean
  export let clearLog: () => void
</script>

<h2>数譜　{logCount}手</h2>
{#if recovered}
  {@const last = setup.players.findIndex((_, i) => !places.includes(i))}
  <div class="stack panel">
    <h3>数譜から初期手札を補完</h3>
    <label class="field">
      {setup.players[last].name}の残った札
      <input class="number" bind:value={remaining} placeholder="例　35X" maxlength="256" />
    </label>
    {#if recovered.error}
      <p class="error" role="alert">{recovered.error}</p>
    {:else if remaining}
      <p role="status">全席の初期手札を数譜に反映しました。</p>
    {/if}
  </div>
{/if}
{#if complete || showDetail}
  <pre class="panel number">{sheet.text}</pre>
{/if}
{#if complete}
  <SheetReview {sheet} {title} {path} />
{/if}
<div class="row">
  <button on:click={() => download(sheet.text, title)}>数譜を保存</button>
  {#if resetConfirm}
    <button class="danger" disabled={busy} on:click={clearLog}>数譜を消して次の対局へ</button>
    <button on:click={() => (resetConfirm = false)}>戻る</button>
  {:else}<button disabled={busy} on:click={() => (resetConfirm = true)}>次の対局</button>{/if}
</div>

<style>
  pre {
    white-space: pre-wrap;
    max-height: 300px;
    overflow: auto;
    font-family: inherit;
  }
</style>
