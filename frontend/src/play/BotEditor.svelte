<script lang="ts">
  import { onDestroy, onMount } from 'svelte'
  import { call, toast, cached, remember, me } from '../app'
  import { buildProject } from '../rules/events/event-trial'
  import { examples } from './bot-sources'
  import { publicBots, type PublishedBot } from './bots'
  import sdk from '../../../rules/bots/sdk.ts?raw'

  export let buildId = ''
  export let target: string | null
  export let label: string
  export let initialSource = examples.auto
  export let source = initialSource
  export let level = 3
  export let trial = false
  export let changed = () => {}
  let list: PublishedBot[] = []
  let opened: PublishedBot | undefined
  const draftKey = 'bot-draft.' + $me.id
  let draft = cached<{ source: string; level: number } | null>(draftKey, null)
  function saveDraft() {
    const next = { source, level }
    if (remember(draftKey, next)) {
      draft = next
      toast('botの下書きを保存しました。')
    } else error = '下書きを保存できません。端末の空き容量を確認してください。'
  }
  let name = '',
    selected = Object.entries(examples).find(([, value]) => value === source)?.[0] ?? 'auto',
    error = ''
  let disposed = false
  let busy = false
  let built = ''
  $: if (source !== built) buildId = ''
  async function refresh() {
    try {
      list = await publicBots()
    } catch (e) {
      error = (e as Error).message
    }
  }
  onMount(() => {
    void refresh()
  })
  onDestroy(() => {
    disposed = true
  })
  async function load() {
    busy = true
    error = ''
    try {
      const entry = list.find((r) => r.id === selected)
      const work = entry
        ? await call<{ project: { bot: string }; buildId?: string }>('rules.get', { id: entry.id })
        : undefined
      if (disposed) return
      source =
        work?.project.bot ??
        (selected === 'draft' ? draft?.source : examples[selected as keyof typeof examples]) ??
        ''
      if (selected === 'draft' && draft) level = draft.level
      buildId = entry?.botTarget && entry.botTarget !== target ? '' : (work?.buildId ?? '')
      built = buildId ? source : ''
      if (entry?.botLevel) level = entry.botLevel
      opened = entry
      name = entry?.own ? entry.name : ''
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = false
    }
  }
  async function build() {
    error = ''
    busy = true
    buildId = ''
    const snapshot = source
    try {
      const result = await buildProject({ bot: snapshot })
      if (disposed || source !== snapshot) return
      built = snapshot
      buildId = result
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = false
    }
  }
  async function publish() {
    if (!target || !buildId || !confirm(label + ' 用のbotとしてこのコードを全員に公開しますか？'))
      return
    busy = true
    error = ''
    try {
      const { id } = await call<{ id: string }>('rules.save', {
        name,
        buildId,
        botTarget: target,
        botLevel: level,
        previous: opened?.own && opened.name === name.trim() ? opened.id : '',
      })
      if (disposed) return
      buildId = id
      await refresh()
      selected = id
      opened = list.find((r) => r.id === id)
      changed()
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
      buildId = ''
      selected = 'auto'
      await refresh()
      changed()
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = false
    }
  }
</script>

<div class="panel stack">
  <h3>{label}のbot</h3>
  {#if trial}<small>戦略は試し対局で使えます。プリセットの保存には含まれません。</small>{/if}
  <small>ビルド時にコードをサーバーへ送信します。公開は任意です。</small>
  <div class="row">
    <select aria-label="botのお手本と公開作品" bind:value={selected} disabled={busy}>
      <option value="auto">汎用の戦略</option>
      <option value="prime">素数大富豪（標準・初心者向け）</option>
      <option value="composite">合成数大富豪</option>
      <option value="semiprime">半素数大富豪</option>
      <option value="classic">普通の大富豪</option>
      <option value="doubt">ダウトの戦略</option>
      <option value="minimal">最小構成</option>
      {#if draft}<option value="draft">この端末のbot下書き</option>{/if}
      {#each list.filter((item) => !item.botTarget || item.botTarget === target || item.own) as item}
        <option value={item.id}>
          {item.name}（{item.author}）v{item.version}{item.botTarget && item.botTarget !== target
            ? '・別のプリセット用'
            : ''}
        </option>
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
    <textarea
      aria-label={trial ? 'botのAssemblyScript' : 'AssemblyScript'}
      bind:value={source}
      disabled={busy}
      spellcheck="false"
      rows="12"></textarea>
  </label>
  <div class="row">
    <label>
      SDKのlevel
      <select bind:value={level} disabled={busy || !!(buildId && opened?.id === buildId)}>
        {#each [1, 2, 3, 4, 5] as n}<option value={n}>{n}</option>{/each}
      </select>
    </label>
    <button disabled={busy || !source.trim()} on:click={saveDraft}>botの下書きを保存</button>
    <button disabled={busy || !source.trim()} on:click={build}>ビルドする</button>
    {#if buildId}<small role="status">ビルド済みです。</small>{/if}
  </div>
  {#if error}<pre class="error" role="alert">{error}</pre>{/if}
  {#if target}<details>
      <summary>コードを公開する</summary>
      <div class="row">
        <label class="field">
          作品名<input bind:value={name} maxlength="40" disabled={busy} />
        </label>
        <button disabled={busy || !name.trim() || !buildId} on:click={publish}>公開する</button>
        {#if opened?.own}<small>別の作品名で公開すると、新しいbotになります。</small><button
            disabled={busy}
            on:click={unpublish}
          >
            公開を取り消す
          </button>{/if}
      </div>
    </details>
  {:else}<small>
      このルール用のbotを公開するには、先にプリセットを公開してその版を開いてください。
    </small>{/if}
</div>

<style>
  pre,
  textarea {
    font-family: monospace;
    font-size: var(--sm);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  select,
  textarea,
  pre {
    min-width: 0;
    max-width: 100%;
  }
</style>
