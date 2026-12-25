<script lang="ts">
  import { download, type Setup } from './board'
  import type { LiveSheet } from './live-trick'
  import SheetReview from './SheetReview.svelte'

  interface Props {
    logCount: number
    setup: Setup
    places: number[]
    recovered: { hands?: string[]; error?: string } | undefined
    remaining: string
    complete: boolean
    showDetail: boolean
    sheet: LiveSheet
    title: string
    path: string
    busy: boolean
    resetConfirm: boolean
    clearLog: () => void
  }

  let {
    logCount,
    setup,
    places,
    recovered,
    remaining = $bindable(),
    complete,
    showDetail,
    sheet,
    title,
    path,
    busy,
    resetConfirm = $bindable(),
    clearLog,
  }: Props = $props()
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
  <button onclick={() => download(sheet.text, title)}>数譜を保存</button>
  {#if resetConfirm}
    <button class="danger" disabled={busy} onclick={clearLog}>数譜を消して次の対局へ</button>
    <button onclick={() => (resetConfirm = false)}>戻る</button>
  {:else}<button disabled={busy} onclick={() => (resetConfirm = true)}>次の対局</button>{/if}
</div>

<style>
  pre {
    white-space: pre-wrap;
    max-height: 300px;
    overflow: auto;
    font-family: inherit;
  }
</style>
