<script lang="ts">
  import { onDestroy } from 'svelte'
  interface Props {
    running: boolean
  }

  let { running }: Props = $props()
  let enabled = $state(false)
  let visible = $state(!document.hidden)
  let lock: WakeLockSentinel | undefined
  let failed = $state(false)
  let serial = 0

  // A pending request may finish after a pause or a route change.
  async function setAwake(wanted: boolean) {
    const id = ++serial
    failed = false
    if (lock) {
      void lock.release().catch(() => {})
      lock = undefined
    }
    if (!wanted) return
    try {
      const current = await navigator.wakeLock.request('screen')
      if (id !== serial) {
        await current.release()
        return
      }
      lock = current
      current.addEventListener(
        'release',
        () => {
          if (id === serial) {
            lock = undefined
            failed = true
          }
        },
        { once: true },
      )
    } catch {
      if (id === serial) failed = true
    }
  }
  $effect(() => {
    void setAwake(enabled && running && visible)
  })
  onDestroy(() => void setAwake(false))
</script>

<svelte:document onvisibilitychange={() => (visible = !document.hidden)} />
{#if 'wakeLock' in navigator}
  <label class="check">
    <input type="checkbox" bind:checked={enabled} />時計の作動中は画面を消灯させない
  </label>
  {#if failed}
    <small role="status">消灯を防げませんでした。端末の省電力設定を確認してください。</small>
  {/if}
{/if}
