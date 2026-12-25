<script lang="ts">
  import { onMount, untrack } from 'svelte'
  import { Download, X } from '@lucide/svelte'
  import notice from './qrcode-notice.txt?raw'
  import { streamSettings } from './broadcast'

  interface Props {
    url: string
    title: string
    close: () => void
  }

  let { url, title, close }: Props = $props()

  let modal = $state<HTMLDialogElement>()!
  let image = $state('')
  let failed = $state(false)
  const link = untrack(() => new URL(url))
  const [route, , ...args] = link.hash.slice(2).split('/')
  const secret =
    route === 'replay'
      ? args.length > (args[1] === 'hand' ? 2 : 1)
      : route === 'overlay'
        ? !!streamSettings(args).key
        : ['room', 'watch'].includes(route) && args.length > 0
  const local =
    ['localhost', '[::1]', '0.0.0.0'].includes(link.hostname) || link.hostname.startsWith('127.')

  onMount(() => {
    modal.showModal()
    let active = true
    // The encoder and private invitation stay on this device. Encode a URL
    // only after an explicit click and release the PNG on close or rotation.
    void import('qrcode-generator')
      .then(({ default: qrcode }) => {
        if (!active) return
        const code = qrcode(0, 'M')
        code.addData(link.href, 'Byte')
        code.make()
        const n = code.getModuleCount()
        const scale = 12
        const surface = document.createElement('canvas')
        surface.width = surface.height = (n + 8) * scale
        const ctx = surface.getContext('2d')
        if (!ctx) throw new Error()
        // The two colours and four-module white border must survive every theme.
        ctx.fillStyle = '#fff'
        ctx.fillRect(0, 0, surface.width, surface.height)
        ctx.fillStyle = '#000'
        for (let row = 0; row < n; row++)
          for (let col = 0; col < n; col++) {
            if (code.isDark(row, col))
              ctx.fillRect((col + 4) * scale, (row + 4) * scale, scale, scale)
          }
        image = surface.toDataURL('image/png')
      })
      .catch(() => {
        if (active) failed = true
      })
    return () => {
      active = false
    }
  })
</script>

<svelte:document
  onvisibilitychange={() => {
    if (secret && document.hidden) close()
  }}
/>
<dialog closedby="any" aria-label={title + 'のQRコード'} bind:this={modal} onclose={close}>
  <div class="stack">
    <div class="spread">
      <h2>{title}</h2>
      <button class="icon" aria-label="閉じる" onclick={() => modal.close()}>
        <X size={20} />
      </button>
    </div>
    {#if secret}
      <p class="warning">招待キーを含みます。招待する人だけに見せてください。</p>
    {/if}
    {#if failed}
      <p class="error" role="alert">
        QRコードを作れませんでした。リンクをコピーして共有してください。
      </p>
    {:else if image}
      <img src={image} alt={title + 'のQRコード'} />
      <div>
        {#if local}
          <p>この端末専用のURLです。ほかの端末からは開けません。</p>
        {/if}
        <small class="muted">{link.host}</small>
      </div>
      <a class="button" href={image} download={'QK++-' + title + '.png'}>
        <Download size={16} />画像を保存
      </a>
    {:else}
      <p role="status">QRコードを準備しています。</p>
    {/if}
    <details>
      <summary>QRコードの生成について</summary>
      <p>この端末内で生成します。QRコードは株式会社デンソーウェーブの登録商標です。</p>
      <p class="license">{notice}</p>
    </details>
  </div>
</dialog>

<style>
  dialog {
    width: 384px;
  }
  .stack {
    gap: 12px;
    font-size: var(--sm);
  }
  img {
    display: block;
    width: min(100%, 288px);
    margin-inline: auto;
    image-rendering: pixelated;
  }
  .license {
    white-space: pre-wrap;
    line-height: 1.5;
    letter-spacing: 0;
    font-size: var(--xs);
    margin-top: 8px;
  }
</style>
