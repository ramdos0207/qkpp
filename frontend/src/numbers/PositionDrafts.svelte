<script lang="ts">
  import { dateText } from '../app'
  import { modified, presetLabel } from '../rules/types'
  import { countCards, noCpuTurnLabel, type Draft } from './position'

  interface Props {
    entries: Draft[]
    current: string
    busy: boolean
    load: (draft: Draft) => void
    duplicate: (draft: Draft) => void
    remove: (draft: Draft) => void
  }

  let { entries, current, busy, load, duplicate, remove }: Props = $props()

  let search = $state('')
  let group = $state('all')
  let deleteKey = $state('')
  let expanded = $state(false)
  const query = $derived(search.trim().normalize('NFKC').toLowerCase())
  const visible = $derived(
    entries.filter((entry) => {
      const d = entry.data
      if (group === 'custom' && !modified(d.settings)) return false
      if (group === 'official' && modified(d.settings)) return false
      return [d.title || '無題', d.collection, presetLabel(d.settings)]
        .join(' ')
        .normalize('NFKC')
        .toLowerCase()
        .includes(query)
    }),
  )
  function choose(entry: Draft, copy = false) {
    deleteKey = ''
    expanded = false
    if (copy) duplicate(entry)
    else load(entry)
  }
</script>

<details bind:open={expanded}>
  <summary>この端末の下書き（{entries.length}件）</summary>
  <div class="stack list">
    <div class="row">
      <input
        type="search"
        class="filter"
        bind:value={search}
        placeholder="題名・作品集・ルール名"
        aria-label="下書きを検索"
      />
      <select bind:value={group} aria-label="下書きのルール">
        <option value="all">すべて</option>
        <option value="official">公式設定</option>
        <option value="custom">改変あり</option>
      </select>
      <small>{visible.length}件 / 上限50件</small>
    </div>
    {#each visible as entry (entry.id)}
      {@const d = entry.data}
      <div class="spread draft">
        <div class="description">
          <div class="row">
            <button class="link" disabled={busy} onclick={() => choose(entry)}>
              {d.title || '無題'}
            </button>
            {#if current === entry.id}<span class="tag">編集中</span>{/if}
            {#if d.noCpuTurn}<span class="tag">{noCpuTurnLabel}</span>{/if}
            {#if entry.recording?.log?.length}
              <span class="tag">手順{entry.recording.log.length}手</span>
            {/if}
          </div>
          <small class="muted">
            {d.collection ? d.collection + '　' : ''}{presetLabel(d.settings)}{modified(d.settings)
              ? '（改変あり）'
              : ''}　
            {d.hands.length}席・{countCards(d)}枚　{dateText(entry.at)}
          </small>
        </div>
        <div class="row">
          {#if deleteKey === entry.id}
            <span>削除しますか？</span>
            <button
              disabled={busy}
              class="danger"
              onclick={() => {
                remove(entry)
                deleteKey = ''
              }}
            >
              削除する
            </button>
            <button onclick={() => (deleteKey = '')}>取り消す</button>
          {:else}
            <button disabled={busy} onclick={() => choose(entry, true)}>複製して開く</button>
            <button disabled={busy} onclick={() => (deleteKey = entry.id)}>削除</button>
          {/if}
        </div>
      </div>
    {:else}
      <p>一致する下書きがありません。検索条件を変えてください。</p>
    {/each}
  </div>
</details>

<style>
  .list {
    margin-top: 16px;
    gap: 8px;
    max-height: 480px;
    overflow: auto;
    padding: 4px;
  }
  .filter {
    flex: 1;
    min-width: 176px;
  }
  .draft {
    border-bottom: 2px solid var(--line);
    padding: 8px 0;
  }
  .description {
    flex: 1;
    min-width: min(220px, 100%);
  }
  .description button {
    text-align: left;
  }
</style>
