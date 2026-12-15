<script lang="ts">
  import { recipeLink } from './recipe-link'
  import type { Settings } from './types'
  export let settings: Settings
  export let seats: number
  let open = false
  let feedback = ''
  let field: HTMLInputElement
  $: link = open ? recipeLink(settings, seats) : ''
  $: if (link || !open) feedback = ''
  async function copy() {
    const current = link
    try {
      await navigator.clipboard.writeText(current)
      if (current === link) feedback = '構成リンクをコピーしました。'
    } catch {
      if (current !== link) return
      field.focus()
      field.select()
      feedback = 'リンクを選択しました。端末でコピーしてください。'
    }
  }
</script>

<details bind:open>
  <summary>公開せずに構成リンクを作る</summary>
  {#if open}
    <div class="stack inner">
      {#if link}
        <small>
          リンクを知る人はこのルールを開いて変更できます。ルールの選択、数値、デッキ、公開設定、試す人数を含みます。名前や本譜、招待鍵は含みません。
        </small>
        {#if settings.openHands}<strong>手札を全員に公開する設定です。</strong>{/if}
        <div class="row">
          <input
            readonly
            value={link}
            bind:this={field}
            aria-label="構成リンク"
            on:focus={() => field.select()}
          />
          <button type="button" on:click={copy}>構成リンクをコピー</button>
        </div>
        {#if feedback}<small role="status">{feedback}</small>{/if}
        <small>同じ版のQK++で開いてください。アドレスがlocalhostの場合はこの端末で使えます。</small>
      {:else}
        <small>
          基本ルールと「すぐに使えるルール」を組み合わせたときに使えます。自作の処理や長い設定を渡すには、画面上部のファイル保存を使ってください。
        </small>
      {/if}
    </div>
  {/if}
</details>

<style>
  .inner {
    gap: 8px;
    padding-block: 12px;
  }
  input {
    min-width: min(100%, 176px);
    flex: 1;
    font-size: var(--sm);
  }
</style>
