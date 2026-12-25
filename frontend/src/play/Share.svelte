<script lang="ts">
  import { Copy, QrCode, Share2 } from '@lucide/svelte'
  import { toast } from '../app'
  import { copyToClipboard } from '../browser'
  import ShareCode from './ShareCode.svelte'
  interface Props {
    path: string
    label?: string
    share?: boolean
    beforeShare?: () => void
  }

  let { path, label = 'リンクをコピー', share = false, beforeShare }: Props = $props()
  let manual = $state('')
  let code = $state('')
  let input = $state<HTMLInputElement>()!
  const url = $derived(location.origin + location.pathname + '#' + path)
  const title = $derived(label.replace(/をコピー$/, ''))
  // Key rotation and replay navigation must never reveal the next URL in place.
  $effect(() => {
    if (manual && manual !== url) manual = ''
  })
  $effect(() => {
    if (code && code !== url) code = ''
  })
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
  <button onclick={copy}><Copy size={16} />{label}</button>
  <button
    class="icon"
    aria-label={title + 'のQRコードを表示'}
    title={title + 'のQRコードを表示'}
    onclick={() => {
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
      onclick={send}
    >
      <Share2 size={20} />
    </button>{/if}
  {#if manual}
    <label class="field">
      リンクを選択してコピーしてください。<input
        bind:this={input}
        readonly
        value={manual}
        onfocus={() => input.select()}
      />
    </label>
  {/if}
</div>
{#if code}<ShareCode {title} url={code} close={() => (code = '')} />{/if}
