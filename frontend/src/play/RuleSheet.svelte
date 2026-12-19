<script lang="ts">
  import { tick } from 'svelte'
  import { Copy, Download } from 'lucide-svelte'
  import { validateDraft, type Preset, type Settings } from '../rules/types'
  import { saveFile } from './download'
  import { ruleSheet } from './ruleSheet'

  export let settings: Settings
  export let against: Preset | undefined = undefined

  let open = false
  let short = false
  let feedback = ''
  let lastText = ''
  let preview: HTMLTextAreaElement
  $: sheet = !validateDraft(settings) ? ruleSheet(settings, short, against) : undefined
  $: if (lastText !== sheet?.text) feedback = ''

  async function copy(text: string) {
    let message = 'ルール説明をコピーしました。'
    try {
      await navigator.clipboard.writeText(text)
    } catch {
      if (sheet?.text !== text || !preview?.isConnected) return
      open = true
      await tick()
      preview.focus()
      preview.select()
      message = '説明文を選択しました。端末のコピー操作を使ってください。'
    }
    if (sheet?.text === text) {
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

{#if sheet}
  <div class="stack sheet">
    <div class="spread">
      <label class="check"><input type="checkbox" bind:checked={short} />概要と変更点だけ</label>
      <div class="row">
        <button type="button" on:click={() => sheet && copy(sheet.text)}>
          <Copy size={16} />ルール説明をコピー
        </button>
        <button type="button" on:click={() => sheet && download(sheet.text)}>
          <Download size={16} />テキストに保存
        </button>
      </div>
    </div>
    <small role="status" class="muted">
      {feedback || '部屋の情報・招待キー・参加者・ソースコードは含みません。'}
    </small>
    <details bind:open>
      <summary>ルール説明のプレビュー</summary>
      <textarea
        aria-label="ルール説明のプレビュー"
        bind:this={preview}
        readonly
        rows="8"
        value={sheet.text}
        spellcheck="false"></textarea>
    </details>
  </div>
{:else}
  <p class="muted">設定の入力を完了するとルール説明を作れます。</p>
{/if}

<style>
  details {
    font-size: var(--sm);
  }
  .sheet {
    gap: 8px;
    padding-top: 16px;
    border-top: 2px solid var(--line);
  }
  textarea {
    margin-top: 8px;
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
