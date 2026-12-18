<script lang="ts">
  import { onDestroy, onMount, tick } from 'svelte'
  import { call, toast, cached, remember, me } from '../app'
  import CodeEditor from '../editor/CodeEditor.svelte'
  import { BuildError, offsetAt, type Issue } from '../editor/diagnostics'
  import { buildProject } from '../rules/events/event-trial'
  import { exampleBot, exampleId, examples } from './bot-sources'
  import { publicBots, type PublishedBot } from './bots'
  import { ArrowUpRight } from 'lucide-svelte'

  export let buildId = ''
  export let target: string | null
  export let label: string
  export let standalone = false
  export let preset: string | undefined = target ?? undefined
  export let level = 3
  export let source = exampleBot(preset)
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
    selected = exampleId(preset),
    error = ''
  let disposed = false
  let busy = false
  let built = ''
  let code: CodeEditor
  let issues: Issue[] = []
  export async function report(problems: Issue[]) {
    error = ''
    issues = problems
    await tick()
    code?.focus(offsetAt(source, problems[0]))
  }
  $: book = source.search(/^function remember\w+\(/m)
  function jumpToBook() {
    code.focus(book)
  }
  $: editPreset = target ?? preset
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
      const item = examples.find((item) => item.id === selected)
      issues = []
      source = work?.project.bot ?? (selected === 'draft' ? draft?.source : item?.source()) ?? ''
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
    issues = []
    busy = true
    buildId = ''
    const snapshot = source
    try {
      const result = await buildProject({ bot: snapshot })
      if (disposed || source !== snapshot) return
      built = snapshot
      buildId = result
    } catch (e) {
      if (disposed || source !== snapshot) return
      if (e instanceof BuildError && e.issues.length) void report(e.issues)
      else error = (e as Error).message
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

<div class="stack" class:panel={!standalone}>
  {#if !standalone}
    <div class="spread">
      <h3>{label}のbot</h3>
      <a
        href={'#/bots' + (editPreset ? '/' + encodeURIComponent(editPreset) : '')}
        target="_blank"
        rel="noopener"
      >
        bot編集を開く <ArrowUpRight size={16} />
      </a>
    </div>
    {#if trial}<small>戦略は試し対局で使えます。プリセットの保存には含まれません。</small>{/if}
  {/if}
  <div class="row sources">
    <label class="field">
      お手本と公開作品
      <select aria-label="botのお手本と公開作品" bind:value={selected} disabled={busy}>
        {#each examples as item}
          <option value={item.id}>{item.name}</option>
        {/each}
        {#if draft}<option value="draft">この端末のbot下書き</option>{/if}
        {#each list.filter((item) => !item.botTarget || item.botTarget === target || item.own) as item}
          <option value={item.id}>
            {item.name}（{item.author}）v{item.version}{item.botTarget && item.botTarget !== target
              ? '・別のプリセット用'
              : ''}
          </option>
        {/each}
      </select>
    </label>
    <button disabled={busy} on:click={load}>コードを読み込む</button>
  </div>
  <div class="stack code">
    <div class="spread">
      <strong>AssemblyScript</strong>
      <div class="row">
        {#if book >= 0}
          <button class="link" disabled={busy} on:click={jumpToBook}>暗記表へ</button>
        {/if}
        <a href="#/guide/bot-sdk" target="_blank" rel="noopener">
          bot SDK <ArrowUpRight size={16} />
        </a>
      </div>
    </div>
    <CodeEditor
      label={trial ? 'botのAssemblyScript' : 'AssemblyScript'}
      language="bot"
      file="bot"
      {issues}
      on:input={() => (issues = [])}
      bind:this={code}
      bind:value={source}
      disabled={busy}
      rows={standalone ? 20 : 12}
    />
  </div>
  <small class="muted">ビルド時にコードをサーバーへ送信します。公開は任意です。</small>
  <div class="row">
    <label class="row">
      SDKのlevel
      <select bind:value={level} disabled={busy || !!(buildId && opened?.id === buildId)}>
        {#each [1, 2, 3, 4, 5] as n}<option value={n}>{n}</option>{/each}
      </select>
    </label>
    <button disabled={busy || !source.trim()} on:click={saveDraft}>botの下書きを保存</button>
    <button class:primary={standalone} disabled={busy || !source.trim()} on:click={build}>
      ビルドする
    </button>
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
  .sources {
    align-items: end;
  }
  .sources label {
    flex: 1 1 16rem;
  }
  label.row,
  button.link,
  a {
    font-size: var(--sm);
    font-weight: 700;
  }
  a {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  label.row select {
    width: auto;
  }
  .code {
    gap: 4px;
  }
  pre {
    font-family: monospace;
    font-size: var(--sm);
    letter-spacing: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  select,
  pre {
    min-width: 0;
    max-width: 100%;
  }
</style>
