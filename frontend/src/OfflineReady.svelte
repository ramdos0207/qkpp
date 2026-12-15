<script lang="ts">
  let working = false
  let waiting = false
  let missing: number | undefined
  let error = ''
  let checked = false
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

  async function check(repair = false) {
    if (!enabled || working) return
    working = true
    error = ''
    missing = undefined
    try {
      let registration = await navigator.serviceWorker.getRegistration()
      if (repair && !registration?.active && !registration?.installing)
        registration = await navigator.serviceWorker.register('/sw.js')
      if (!registration?.active) {
        error = registration?.installing
          ? '端末に保存しています。少し待ってから確認してください。'
          : '保存を開始できませんでした。接続と空き容量を確認してから、画面を開き直してください。'
        return
      }
      waiting = Boolean(registration.waiting)
      missing = await inventory(registration.active, repair)
    } catch {
      error = repair
        ? '保存できませんでした。通信と端末の空き容量を確認してください。'
        : '保存状況を確認できませんでした。通信がある場所で画面を開き直してください。'
    } finally {
      working = false
      checked = true
    }
  }
</script>

<details
  on:toggle={(event) => {
    if (event.currentTarget.open) void check()
  }}
>
  <summary>通信がない会場で使う</summary>
  <div class="stack panel">
    <p>
      時計、素数判定、数譜の記録と保存をこの端末で使えます。ほかの端末へのミラーリングと記録の提出には通信が必要です。
    </p>
    {#if enabled}
      <div aria-live="polite">
        {#if working}
          <p>保存状況を確認しています。</p>
        {:else if error}
          <p class="error">{error}</p>
        {:else if missing === 0}
          <b class="accent">必要なファイルはすべて保存されています。</b>
        {:else if checked}
          <p class="error">保存されていないファイルが{missing}件あります。</p>
        {/if}
      </div>
      {#if waiting}
        <p>
          新しい版を保存しました。対局後に数譜を保存してから、QK++をすべて閉じて開き直すと切り替わります。
        </p>
      {/if}
      <div class="row">
        <button disabled={working} on:click={() => check()}>保存状況を確認</button>
        {#if missing || error}
          <button disabled={working} on:click={() => check(true)}>不足分を保存</button>
        {/if}
      </div>
      <small class="muted">
        会場へ行く前に通信を切って開き直し、時計と判定を試してください。ブラウザのデータを消去すると保存したファイルも消えます。
      </small>
    {:else}
      <p>
        オフラインでの起動には、HTTPSまたはlocalhostで配信された本番版と対応ブラウザが必要です。
      </p>
    {/if}
  </div>
</details>
