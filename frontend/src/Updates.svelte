<script lang="ts">
  import { onMount } from 'svelte'
  import { online } from './app'

  interface Props {
    settings?: boolean
    disabled?: boolean
  }

  let { settings = false, disabled = false }: Props = $props()
  const enabled = import.meta.env.PROD && 'serviceWorker' in navigator && window.isSecureContext
  const manager = enabled ? navigator.serviceWorker : undefined
  let registration = $state<ServiceWorkerRegistration>()
  let waiting: ServiceWorker | null = $state(null)
  let installing = $state(false)
  let checking = $state(false)
  let applying = $state(false)
  let hidden = $state(false)
  let message = $state('')
  let alive = true
  let connected = $state(false)
  let lastCheck = 0
  const listeners = new AbortController()
  const signal = listeners.signal

  function observe() {
    if (!registration || !alive) return
    const worker = registration.installing
    if (worker) {
      installing = true
      worker.addEventListener(
        'statechange',
        () => {
          if (worker.state === 'installed' || worker.state === 'redundant') {
            installing = false
            waiting = registration?.waiting ?? null
            if (waiting) hidden = false
            if (worker.state === 'redundant' && settings)
              message = '更新を保存できませんでした。通信と端末の空き容量を確認してください。'
          }
        },
        { signal },
      )
    }
    waiting = registration.waiting
  }
  onMount(() => {
    if (!manager) return
    void manager.ready.then((reg) => {
      if (!alive) return
      registration = reg
      observe()
      reg.addEventListener('updatefound', observe, { signal })
    })
    document.addEventListener(
      'visibilitychange',
      () => {
        if (!document.hidden && $online && Date.now() - lastCheck > 60000) void check(false)
      },
      { signal },
    )
    return () => {
      alive = false
      listeners.abort()
    }
  })

  async function check(manual: boolean) {
    if (!registration || applying || checking || installing) return
    checking = true
    lastCheck = Date.now()
    if (manual) {
      hidden = false
      message = ''
    }
    try {
      await registration.update()
      waiting = registration.waiting
      if (manual && !waiting && !registration.installing) message = '最新版を使用しています。'
    } catch {
      if (manual) message = '更新を確認できません。通信を確認してもう一度お試しください。'
    } finally {
      checking = false
    }
  }

  async function apply() {
    if (!waiting || !manager || applying || disabled) return
    const target = waiting
    const page = location.href
    applying = true
    message = ''
    const { port1, port2 } = new MessageChannel()
    const fallback = '更新を反映できません。QK++をすべて閉じてから開き直してください。'
    let done = false
    const finish = (notice: string) => {
      if (done) return
      done = true
      port1.close()
      clearTimeout(timer)
      applying = false
      message = notice
    }
    const timer = setTimeout(() => finish(fallback), 10000)
    manager.addEventListener(
      'controllerchange',
      () => {
        if (done) return
        finish('')
        if (alive && page === location.href && !disabled) location.reload()
      },
      { signal, once: true },
    )
    port1.onmessage = ({ data }) => {
      if (data?.status === 'other')
        finish('ほかのQK++のタブやアプリを閉じてから、もう一度お試しください。')
      else if (data?.status !== 'applying') finish(fallback)
    }
    try {
      target.postMessage('qkpp:activate', [port2])
    } catch {
      finish(fallback)
    }
  }
  $effect(() => {
    if ($online && !connected && registration) {
      connected = true
      void check(false)
    }
  })
  $effect(() => {
    if (!$online) connected = false
  })
</script>

{#if enabled && (settings || ((waiting || applying) && !hidden))}
  <section class="updates" class:panel={!settings} aria-label="アプリの更新">
    <div class="spread">
      {#if settings}<h3>アプリの更新</h3>{:else}<b>新しい版を利用できます。</b>{/if}
      <div class="row">
        {#if waiting || applying}
          <button disabled={applying || disabled || installing} onclick={apply}>
            {applying ? '切り替え中…' : '更新して開き直す'}
          </button>
          {#if !settings}
            <button class="link" disabled={applying} onclick={() => (hidden = true)}>
              あとで
            </button>
          {/if}
        {:else if settings}
          <button
            disabled={!registration || checking || installing || !$online}
            onclick={() => check(true)}
          >
            {installing ? '保存中…' : checking ? '確認中…' : '更新を確認'}
          </button>
        {/if}
      </div>
    </div>
    {#if message}<small role="status">{message}</small>{/if}
    {#if waiting && disabled && settings}<small>
        編集中の設定を保存すると切り替えられます。
      </small>{/if}
    {#if settings && !$online}<small>接続後に更新を確認できます。</small>{/if}
  </section>
{/if}

<style>
  .updates {
    display: grid;
    gap: 8px;
    grid-template-columns: minmax(0, 1fr);
  }
  .updates.panel {
    padding: 12px 16px;
    margin-bottom: 16px;
  }
  .updates button {
    font-size: var(--sm);
  }
</style>
