<script lang="ts">
  import { onDestroy, onMount } from 'svelte'
  import { call, toast } from '../app'
  import { TrialSession } from '../rules/trial-session'
  import auto from '../../../rules/bots/auto.ts?raw'
  import prime from '../../../rules/presets/prime/strategy.ts?raw'
  import composite from '../../../rules/presets/prime/compositeStrategy.ts?raw'
  import semiprime from '../../../rules/presets/prime/semiprimeStrategy.ts?raw'
  import classic from '../../../rules/presets/classic/strategy.ts?raw'
  import minimal from '../../../rules/presets/minimal/strategy.ts?raw'
  import doubt from '../../../rules/presets/doubt/strategy.ts?raw'
  import sdk from '../../../rules/bots/sdk.ts?raw'

  export let wasm = ''
  const examples = { auto, prime, composite, semiprime, classic, doubt, minimal }
  type Entry = { id: string; name: string; author: string; own: boolean; format: string }
  let list: Entry[] = []
  let opened: Entry | undefined
  let source = auto,
    name = '',
    selected = 'auto',
    error = ''
  let worker: Worker | undefined,
    timer = 0,
    busy = false
  let built = ''
  $: if (source !== built) wasm = ''
  async function refresh() {
    try {
      list = (await call<Entry[]>('rules.list')).filter((r) => r.format === 'bot')
    } catch (e) {
      error = (e as Error).message
    }
  }
  onMount(() => {
    void refresh()
  })
  function stop() {
    worker?.terminate()
    worker = undefined
    clearTimeout(timer)
    busy = false
  }
  onDestroy(stop)
  async function load() {
    busy = true
    error = ''
    try {
      const entry = list.find((r) => r.id === selected)
      source = entry
        ? (await call<{ project: { bot: string } }>('rules.get', { id: entry.id })).project.bot
        : examples[selected as keyof typeof examples]
      opened = entry
      name = entry?.own ? entry.name : ''
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = false
    }
  }
  function build() {
    error = ''
    busy = true
    const snapshot = source
    worker = new Worker(new URL('../rules/events/bot.worker.ts', import.meta.url), {
      type: 'module',
    })
    timer = window.setTimeout(() => {
      stop()
      error = 'ビルドが時間切れになりました。コードを短くしてください。'
    }, 20000)
    worker.onerror = () => {
      stop()
      error = 'コンパイラを起動できません。再読み込みしてください。'
    }
    worker.onmessage = async ({ data }) => {
      clearTimeout(timer)
      const compiler = worker
      try {
        if (data.error) throw Error(data.error)
        await new TrialSession().ask('events.validateBot', { wasm: data.wasm })
        if (worker !== compiler) return
        built = snapshot
        wasm = data.wasm
      } catch (e) {
        error = (e as Error).message
      } finally {
        if (worker === compiler) stop()
      }
    }
    worker.postMessage(snapshot)
  }
  async function publish() {
    if (!wasm || !confirm('このコードを全員に公開しますか？')) return
    busy = true
    error = ''
    try {
      const { id } = await call<{ id: string }>('rules.save', {
        name,
        project: { bot: source },
        previous: opened?.own && opened.name === name.trim() ? opened.id : '',
      })
      await refresh()
      selected = id
      opened = list.find((r) => r.id === id)
      toast('botを公開しました。')
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = false
    }
  }
  async function unpublish() {
    if (!opened?.own || !confirm('このbotの全版を公開一覧から削除しますか？')) return
    busy = true
    try {
      await call('rules.delete', { id: opened.id, latest: opened.id })
      opened = undefined
      selected = 'auto'
      await refresh()
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = false
    }
  }
</script>

<div class="panel stack">
  <h3>自作bot</h3>
  <small>コードを編集してビルドすると、この卓で使えます。公開は任意です。</small>
  <div class="row">
    <select aria-label="botのお手本と公開作品" bind:value={selected} disabled={busy}>
      <option value="auto">汎用の戦略</option>
      <option value="prime">素数大富豪（標準・初心者向け）</option>
      <option value="composite">合成数大富豪</option>
      <option value="semiprime">半素数大富豪</option>
      <option value="classic">普通の大富豪</option>
      <option value="doubt">ダウトの戦略</option>
      <option value="minimal">最小構成</option>
      {#each list as item}
        <option value={item.id}>{item.name}（{item.author}）</option>
      {/each}
    </select>
    <button disabled={busy} on:click={load}>コードを読み込む</button>
  </div>
  <details>
    <summary>使える関数</summary>
    <pre>{sdk}</pre>
  </details>
  <label class="field">
    AssemblyScript
    <textarea bind:value={source} disabled={busy} spellcheck="false" rows="12"></textarea>
  </label>
  <div class="row">
    <button disabled={busy || !source.trim()} on:click={build}>ビルドする</button>
    {#if wasm}<small role="status">ビルド済みです。「botを追加」で参加できます。</small>{/if}
  </div>
  {#if error}<pre class="error" role="alert">{error}</pre>{/if}
  <details>
    <summary>コードを公開する</summary>
    <div class="row">
      <label class="field">作品名<input bind:value={name} maxlength="40" disabled={busy} /></label>
      <button disabled={busy || !name.trim() || !wasm} on:click={publish}>公開する</button>
      {#if opened?.own}<button disabled={busy} on:click={unpublish}>公開を取り消す</button>{/if}
    </div>
  </details>
</div>

<style>
  pre,
  textarea {
    font-family: monospace;
    font-size: var(--sm);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  select {
    max-width: 100%;
  }
</style>
