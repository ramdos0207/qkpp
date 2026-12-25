<script lang="ts">
  import { onMount } from 'svelte'

  let working = $state(false)
  let missing = $state<number>()
  let error = $state('')
  const enabled = import.meta.env.PROD && 'serviceWorker' in navigator && window.isSecureContext

  function inventory(worker: ServiceWorker, repair: boolean) {
    return new Promise<number>((resolve, reject) => {
      const { port1, port2 } = new MessageChannel()
      const timer = setTimeout(
        () => {
          port1.close()
          reject()
        },
        repair ? 30000 : 8000,
      )
      port1.onmessage = ({ data }) => {
        clearTimeout(timer)
        port1.close()
        if (Number.isInteger(data?.count)) resolve(data.count)
        else reject()
      }
      worker.postMessage(repair ? 'qkpp:repair' : 'qkpp:check', [port2])
    })
  }

  onMount(() => {
    if (enabled) void check()
  })

  async function check(repair = false) {
    if (working) return
    working = true
    error = ''
    let timer: number | undefined
    try {
      if (repair && !(await navigator.serviceWorker.getRegistration()))
        await navigator.serviceWorker.register('/sw.js')
      // On the first visit the app may still be installing its offline files.
      const registration = await Promise.race([
        navigator.serviceWorker.ready,
        new Promise<never>((_, reject) => {
          timer = window.setTimeout(reject, 30000)
        }),
      ])
      if (!registration.active) throw new Error()
      missing = await inventory(registration.active, repair)
    } catch {
      error = repair
        ? '保存できませんでした。通信と端末の空き容量を確認してください。'
        : '保存状況を確認できませんでした。通信がある場所でもう一度お試しください。'
    } finally {
      clearTimeout(timer)
      working = false
    }
  }
</script>

<div class="row" role="status">
  {#if !enabled}
    <small class="muted">この環境ではオフライン判定を利用できません。</small>
  {:else if working}
    <small class="muted">オフライン判定の準備状況を確認しています。</small>
  {:else if error || missing}
    <small class="error">{error || '保存されていないファイルが' + missing + '件あります。'}</small>
    <button onclick={() => check(true)}>不足分を保存</button>
  {:else if missing === 0}
    <small class="accent">オフラインでの判定に必要なファイルがすべて保存されています。</small>
  {/if}
</div>
