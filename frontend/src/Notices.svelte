<script lang="ts">
  import { query, mutate } from './query'
  import { dateText, go, online } from './app'
  type Notice = {
    id: string
    kind: string
    message: string
    path: string
    at: number
    read: boolean
  }
  const kinds: Record<string, string> = {
    async: '通信対局',
    turn: '通常の手番',
    invite: '招待',
    event: '大会',
    follow: 'フォロー',
    club: 'クラブ',
    other: 'その他',
  }
  const notices = query<Notice[]>('notices.list')
  let unreadOnly = false
  let kind = ''
  let busy = false
  $: group = ($notices.data || []).filter((n) => !kind || n.kind === kind)
  $: unread = group.filter((n) => !n.read)
  $: filtered = unreadOnly ? unread : group

  async function mark(data: object) {
    if (busy) return
    busy = true
    try {
      await mutate('notices.read', data)
    } finally {
      busy = false
    }
  }
  async function open(n: Notice) {
    if (!n.read) await mark({ id: n.id })
    if (n.path) go(n.path)
  }
</script>

<div class="page">
  <div class="spread">
    <h1>通知</h1>
    <a href="#/settings/notices">通知の設定</a>
  </div>
  <div class="spread">
    <div class="row">
      <select bind:value={kind} aria-label="通知の種類">
        <option value="">すべての通知</option>
        {#each Object.entries(kinds) as [key, label]}<option value={key}>{label}</option>{/each}
      </select>
      <label class="check">
        <input type="checkbox" bind:checked={unreadOnly} />未読のみ（{unread.length}件）
      </label>
    </div>
    <button
      disabled={!unread.length || busy || !$online}
      on:click={() => mark(kind ? { kind } : {})}
    >
      {kind ? kinds[kind] + 'を既読にする' : 'すべて既読にする'}
    </button>
  </div>
  {#if $notices.error}<p class="error" role="alert">{$notices.error}</p>
  {:else if !$notices.data && $online}<p class="empty" role="status">読み込み中…</p>
  {:else}
    <div>
      {#each filtered as n (n.id)}
        <div class="entry">
          <button class="bare open" class:unread={!n.read} on:click={() => open(n)}>
            <span class="row">
              {#if !n.read}<small class="tag">未読</small>{/if}
              <small class="muted">{kinds[n.kind] || 'その他'}</small>
              <small class="muted num">{dateText(n.at)}</small>
            </span>
            <span>{n.message}</span>
          </button>
          <button
            class="bare toggle"
            disabled={busy || !$online}
            on:click={() => mark({ id: n.id, read: !n.read })}
          >
            {n.read ? '未読に戻す' : '既読にする'}
          </button>
        </div>
      {:else}
        <p class="panel empty">{unreadOnly ? '未読の通知はありません。' : '通知はありません。'}</p>
      {/each}
    </div>
  {/if}
</div>

<style>
  select {
    width: auto;
    max-width: 100%;
  }
  .entry {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px;
    border-bottom: 2px solid var(--line);
    padding-block: 8px;
  }
  .open.bare {
    display: grid;
    flex: 1 1 18rem;
    min-width: 0;
    justify-content: start;
    gap: 8px;
    padding: 8px;
    text-align: left;
    font-size: var(--md);
    font-weight: 400;
  }
  .toggle.bare {
    margin-left: auto;
    color: var(--accent);
    padding-inline: 8px;
    font-size: var(--sm);
  }
  .open.unread {
    font-weight: 700;
  }
  .entry button:hover {
    background: var(--surface);
  }
  .tag {
    background: var(--subtle);
    color: var(--accent);
  }
</style>
