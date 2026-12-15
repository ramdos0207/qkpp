<script lang="ts">
  import { Copy, Share2 } from 'lucide-svelte'
  import { toast } from '../app'
  export let path: string
  export let label = 'リンクをコピー'
  export let share = false
  export let beforeShare: (() => void) | undefined = undefined
  let manual = false
  let input: HTMLInputElement
  $: url = location.origin + location.pathname + '#' + path
  async function copy() {
    beforeShare?.()
    try {
      await navigator.clipboard.writeText(url)
      toast('リンクをコピーしました。')
    } catch {
      manual = true
      requestAnimationFrame(() => {
        input?.focus()
        input?.select()
      })
    }
  }
  async function send() {
    beforeShare?.()
    try {
      await navigator.share({ title: 'QK++', url })
    } catch (e) {
      if ((e as Error).name !== 'AbortError') await copy()
    }
  }
</script>

<div class="row">
  <button on:click={copy}><Copy size={16} />{label}</button>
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
        value={url}
        on:focus={() => input.select()}
      />
    </label>
  {/if}
</div>
