<script lang="ts">
  import { Copy, QrCode, Share2 } from 'lucide-svelte'
  import { toast } from '../app'
  import { copyToClipboard } from '../browser'
  import ShareCode from './ShareCode.svelte'
  export let path: string
  export let label = 'リンクをコピー'
  export let share = false
  export let beforeShare: (() => void) | undefined = undefined
  let manual = ''
  let code = ''
  let input: HTMLInputElement
  $: url = location.origin + location.pathname + '#' + path
  $: title = label.replace(/をコピー$/, '')
  // Key rotation and replay navigation must never reveal the next URL in place.
  $: if (manual && manual !== url) manual = ''
  $: if (code && code !== url) code = ''
  async function copy() {
    beforeShare?.()
    const current = url
    if (await copyToClipboard(current)) {
      toast('リンクをコピーしました。')
      return
    }
    if (url !== current) return
    manual = current
    requestAnimationFrame(() => {
      input?.focus()
      input?.select()
    })
  }
  async function send() {
    beforeShare?.()
    const current = url
    try {
      await navigator.share({ title: 'QK++', url: current })
    } catch (e) {
      if ((e as Error).name !== 'AbortError' && current === url) await copy()
    }
  }
</script>

<div class="row">
  <button on:click={copy}><Copy size={16} />{label}</button>
  <button
    class="icon"
    aria-label={title + 'のQRコードを表示'}
    title={title + 'のQRコードを表示'}
    on:click={() => {
      beforeShare?.()
      code = url
    }}
  >
    <QrCode size={20} />
  </button>
  {#if share && typeof navigator.share === 'function'}<button
      class="icon"
      aria-label="共有"
      title="共有"
      on:click={send}
    >
      <Share2 size={20} />
    </button>{/if}
  {#if manual}
    <label class="field">
      リンクを選択してコピーしてください。<input
        bind:this={input}
        readonly
        value={manual}
        on:focus={() => input.select()}
      />
    </label>
  {/if}
</div>
{#if code}<ShareCode {title} url={code} close={() => (code = '')} />{/if}
