<script lang="ts">
  import { onMount } from 'svelte'
  import { call } from '../../app'
  import { descriptions } from '../descriptions'
  import { presets } from '../types'
  import { titles, versions } from './catalog.js'
  import type { Publication } from './types'

  export let path: string
  export let draft: boolean
  let query = ''
  let loading = true
  let error = ''
  let publications: Publication[] = []
  let selection: Record<string, string> = {}

  const examples = (Object.keys(titles) as (keyof typeof titles)[]).map((id) => ({
    id,
    name: titles[id],
    official: Object.hasOwn(presets, id),
    summary: descriptions[id],
  }))
  $: search = query.trim().toLowerCase()
  $: builtIn = examples.filter((r) => (r.name + ' ' + r.summary).toLowerCase().includes(search))
  $: shared = publications.filter((r) =>
    [r.name, r.author, r.summary].join(' ').toLowerCase().includes(search),
  )
  $: sections = [
    { title: '公式プリセット', items: builtIn.filter((r) => r.official) },
    { title: '自分の公開プリセット', items: shared.filter((r) => r.own) },
    { title: 'ほかの人の公開プリセット', items: shared.filter((r) => !r.own) },
    { title: '作例', items: builtIn.filter((r) => !r.official) },
  ]

  async function list() {
    loading = true
    error = ''
    try {
      const rows = await call<(Publication & { format: string })[]>('rules.list')
      publications = rows.filter((r) => r.format === 'toml')
    } catch (e) {
      error = (e as Error).message
    } finally {
      loading = false
    }
  }
  onMount(() => {
    void list()
  })

  async function remove(entry: Publication) {
    if (!confirm('プリセット「' + entry.name + '」のすべての版を削除しますか？')) return
    try {
      await call('rules.delete', { id: entry.latest, latest: entry.latest })
      publications = publications.filter((r) => r.id !== entry.id)
    } catch (e) {
      error = (e as Error).message
    }
  }
</script>

<div class="page">
  <div class="spread">
    <h1>ルールとプリセット</h1>
    <div class="row links">
      <a href="#/bots">bot編集</a>
      <a href="#/guide/bot-sdk">bot SDK</a>
      <a href="#/guide/rules">ルールの作り方</a>
      <a href="#/guide/assemblyscript">AssemblyScript の書き方</a>
    </div>
  </div>
  <div class="spread">
    <input
      type="search"
      aria-label="プリセットを検索"
      placeholder="作品名・作者・説明で検索"
      bind:value={query}
    />
    {#if draft}<a class="button" href={path + '/draft'}>この端末の下書きを開く</a>{/if}
  </div>
  {#if error}
    <div class="row">
      <p class="error" role="alert">{error}</p>
      <button on:click={list}>一覧を再読み込み</button>
    </div>
  {:else if loading}
    <p class="muted" role="status">公開プリセットを読み込んでいます。</p>
  {:else if !builtIn.length && !shared.length}
    <p class="empty" role="status">一致する作品がありません。検索語を変えてください。</p>
  {/if}
  {#each sections as section}
    {#if section.items.length}
      <section class="stack" aria-label={section.title}>
        <h2>{section.title}</h2>
        <div class="grid">
          {#each section.items as item (item.id)}
            {@const entry = 'history' in item ? item : undefined}
            {@const choices = entry
              ? entry.history.map((r) => ({ id: r.id, label: 'v' + r.version, summary: r.summary }))
              : versions(item.id).map((v) => ({ id: v, label: v, summary: item.summary }))}
            {@const chosen = choices.find((r) => r.id === selection[item.id]) ?? choices[0]}
            {@const href = path + (entry ? '/shared/' : '/compose/' + item.id + '/') + chosen.id}
            <article class="panel stack" aria-label={item.name}>
              <h3>{item.name}</h3>
              {#if entry}
                <small class="muted">作者　{entry.author}</small>
              {/if}
              {#if chosen.summary}<p>{chosen.summary}</p>{/if}
              {#if !entry && chosen !== choices[0]}
                <small class="muted">
                  この版では、誤宣言した札を手札で{chosen.id === 'v2' || item.id === 'composite'
                    ? '公開します'
                    : '公開しません'}。
                </small>
              {/if}
              <div class="row controls">
                <select
                  aria-label={item.name + 'のバージョン'}
                  value={chosen.id}
                  on:change={(e) => (selection[item.id] = e.currentTarget.value)}
                >
                  {#each choices as choice, i}
                    <option value={choice.id}>{choice.label}{i === 0 ? '（最新版）' : ''}</option>
                  {/each}
                </select>
                <a class="button" {href}>
                  開く<span class="sr-only">　{item.name} {chosen.label}</span>
                </a>
              </div>
              {#if entry?.own}
                <button class="link" on:click={() => remove(entry)}>プリセットを削除する</button>
              {/if}
            </article>
          {/each}
        </div>
      </section>
    {/if}
  {/each}
</div>

<style>
  .links {
    gap: 8px 16px;
    font-size: var(--sm);
  }
  input {
    max-width: 28rem;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(20rem, 100%), 1fr));
    gap: 16px;
  }
  article {
    gap: 8px;
    padding: 16px;
  }
  p {
    font-size: var(--sm);
  }
  .controls {
    margin-top: auto;
    padding-top: 8px;
  }
  select {
    flex: 1 1 8rem;
    font-size: var(--sm);
  }
  .link {
    align-self: start;
    padding-block: 8px;
  }
</style>
