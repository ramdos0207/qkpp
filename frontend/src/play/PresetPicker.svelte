<script lang="ts">
  import { parse } from 'smol-toml'
  import { me, storageKey } from '../app'
  import { localProject } from '../rules/events/projects'
  import { query } from '../query'
  import type { Project, Publication } from '../rules/events/types'
  import type { CustomPreset } from './roomConfig'

  let draft = $state(localProject($me.id))
  interface Props {
    choose: (preset: CustomPreset) => void
  }

  let { choose }: Props = $props()

  type Entry = Publication & { format: string }
  let request = $state(query<Entry[]>('rules.list'))
  let search = $state('')
  let versions: Record<string, string> = $state({})

  function nameOf(project: Project | null) {
    if (!project) return ''
    try {
      const name = parse(project.toml).name
      return typeof name === 'string' ? name.trim() : ''
    } catch {
      return ''
    }
  }

  const local = $derived(nameOf(draft))
  const term = $derived(search.trim().toLowerCase())
  const matches = $derived(
    ($request.data ?? []).filter(
      (r) =>
        r.format === 'toml' && [r.name, r.author, r.summary].join(' ').toLowerCase().includes(term),
    ),
  )
  const showDraft = $derived(draft && (local + ' この端末の下書き').toLowerCase().includes(term))
  const groups = $derived([
    { title: '自分の公開プリセット', rows: matches.filter((r) => r.own) },
    { title: 'ほかの人の公開プリセット', rows: matches.filter((r) => !r.own) },
  ])
</script>

<svelte:window
  onstorage={(e) => {
    if (e.key === storageKey('event-project.' + $me.id) || e.key === null)
      draft = localProject($me.id)
  }}
/>

<div class="stack">
  <input
    type="search"
    aria-label="プリセットを検索"
    placeholder="作品名・作者・説明で検索"
    bind:value={search}
  />
  {#if showDraft}
    <section class="panel spread">
      <div>
        <h3>この端末の下書き</h3>
        {#if local}<b class="accent">{local}</b>
        {:else}<small class="error">下書きのTOMLとプリセット名を確認してください。</small>{/if}
      </div>
      <button
        disabled={!local}
        onclick={() => draft && choose({ source: 'draft', name: local, project: draft })}
      >
        下書きを使う
      </button>
    </section>
  {/if}
  {#if $request.error}
    <div class="row">
      <span class="error" role="alert">{$request.error}</span>
      <button onclick={() => (request = query<Entry[]>('rules.list'))}>再読み込み</button>
    </div>
  {:else if !$request.data}
    <p class="muted" role="status">公開プリセットを読み込んでいます。</p>
  {:else if !matches.length && !showDraft}
    <p class="empty" role="status">
      {term ? '一致するプリセットがありません。' : 'この端末の下書きや公開プリセットはありません。'}
    </p>
  {/if}
  {#each groups as group}
    {#if group.rows.length}
      <section aria-label={group.title}>
        <h3>{group.title}</h3>
        {#each group.rows as entry (entry.id)}
          {@const revision =
            entry.history.find((v) => v.id === versions[entry.id]) ?? entry.history[0]}
          <article class="spread" aria-label={entry.name}>
            <div class="info">
              <b>{entry.name}</b>
              {#if !entry.own}<small class="muted">　{entry.author}</small>{/if}
              {#if revision.summary}<p>{revision.summary}</p>{/if}
            </div>
            <div class="row">
              <select
                aria-label={entry.name + 'のバージョン'}
                value={revision.id}
                onchange={(e) => (versions[entry.id] = e.currentTarget.value)}
              >
                {#each entry.history as v, i}
                  <option value={v.id}>v{v.version}{i === 0 ? '（最新）' : ''}</option>
                {/each}
              </select>
              <button
                onclick={() =>
                  choose({
                    source: 'published',
                    name: entry.name,
                    author: entry.author,
                    id: revision.id,
                    version: revision.version,
                  })}
              >
                使う
              </button>
            </div>
          </article>
        {/each}
      </section>
    {/if}
  {/each}
  <small class="muted">
    自作・公開プリセットは非レート戦です。保存しても下書きは公開されません。
    <a href="#/rules" target="_blank" rel="noopener">プリセットを作る（別タブ）</a>
  </small>
</div>

<style>
  .panel {
    padding: 16px;
  }
  article {
    padding-block: 12px;
    border-bottom: 2px solid var(--line);
  }
  .info {
    flex: 1 1 16rem;
  }
  p,
  select {
    font-size: var(--sm);
  }
  select {
    width: auto;
  }
</style>
