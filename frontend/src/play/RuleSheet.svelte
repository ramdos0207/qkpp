<script lang="ts">
  import { Copy, Download } from 'lucide-svelte'
  import { validateDraft, type Preset, type Settings } from '../rules/types'
  import { saveFile } from './download'
  import { ruleSheet } from './ruleSheet'

  export let settings: Settings
  export let against: Preset | undefined = undefined

  let open = false
  let short = false
  let includeNames = false
  let agreed = ''
  let feedback = ''
  let lastText = ''
  let preview: HTMLTextAreaElement
  $: names = open ? JSON.stringify(settings.modules.map((mod) => mod.name)) : ''
  $: if (names !== agreed) {
    includeNames = false
    agreed = names
  }
  $: sheet =
    open && !validateDraft(settings) ? ruleSheet(settings, short, includeNames, against) : undefined
  $: if (lastText !== sheet?.text) feedback = ''

  async function copy(text: string) {
    let message = 'ルール説明をコピーしました。'
    try {
      await navigator.clipboard.writeText(text)
    } catch {
      if (sheet?.text !== text || !open) return
      preview.focus()
      preview.select()
      message = '説明文を選択しました。端末のコピー操作を使ってください。'
    }
    if (sheet?.text === text && open) {
      lastText = text
      feedback = message
    }
  }

  function download(text: string) {
    saveFile(
      new Blob([text + '\n'], { type: 'text/plain;charset=utf-8' }),
      short ? 'qk-rules-summary.txt' : 'qk-rules.txt',
    )
  }
</script>

<details bind:open>
  <summary>ルール説明をコピー・保存</summary>
  {#if sheet}
    <div class="stack sheet">
      <div class="row">
        <label class="check"><input type="checkbox" bind:checked={short} />概要と変更点だけ</label>
        {#if sheet.custom}
          <label class="check">
            <input type="checkbox" bind:checked={includeNames} />自作ルール名を含める
          </label>
        {/if}
      </div>
      {#if sheet.custom}
        <small class="muted">
          {#if includeNames && sheet.hidden}
            リンクや識別子に見える名前などは伏せました。
          {:else if includeNames}
            名前に個人情報が含まれていないか、共有前に確認してください。
          {:else}
            組み込み以外の名前と設定の説明は番号で表示します。
          {/if}
        </small>
      {/if}
      <textarea
        aria-label="ルール説明のプレビュー"
        bind:this={preview}
        readonly
        rows="8"
        value={sheet.text}
        spellcheck="false"></textarea>
      <div class="row">
        <button type="button" on:click={() => sheet && copy(sheet.text)}>
          <Copy size={16} />ルール説明をコピー
        </button>
        <button type="button" on:click={() => sheet && download(sheet.text)}>
          <Download size={16} />テキストに保存
        </button>
      </div>
      <small role="status" class="muted">
        {feedback || '部屋の情報・招待鍵・参加者・ソースコードは含みません。'}
      </small>
    </div>
  {:else if open}
    <p class="muted">設定の入力を完了するとルール説明を作れます。</p>
  {/if}
</details>

<style>
  details {
    font-size: var(--sm);
  }
  .sheet {
    gap: 8px;
    margin-top: 12px;
  }
  textarea {
    width: 100%;
    min-width: 0;
    resize: vertical;
    font-size: var(--sm);
    line-height: 1.7;
    font-variant-numeric: tabular-nums;
  }
  button {
    font-size: var(--sm);
    padding-inline: 8px;
  }
</style>
