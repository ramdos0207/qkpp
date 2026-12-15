<script lang="ts">
  import { query, mutate } from './query'
  import { me, dateText, go } from './app'
  const notices =
    query<{ id: string; message: string; path: string; at: number; read: boolean }[]>(
      'notices.list',
    )
  let unreadOnly = false
  async function open(id: string, path: string) {
    await mutate('notices.read', { id })
    if (path) go(path)
  }
</script>

<div class="page">
  <div class="spread">
    <h1>通知</h1>
    <a href="#/settings">環境設定</a>
  </div>
  <div class="spread">
    <label class="check">
      <input type="checkbox" bind:checked={unreadOnly} />未読のみ（{$me.unread}件）
    </label>
    <button disabled={!$me.unread} on:click={() => mutate('notices.read')}>すべて既読にする</button>
  </div>
  <div>
    {#each $notices.data?.filter((n) => !unreadOnly || !n.read) || [] as n}
      <button class="bare entry" class:unread={!n.read} on:click={() => open(n.id, n.path)}>
        <span>
          {#if !n.read}<b class="tag">未読</b>　{/if}{n.message}
        </span>
        <small class="muted">{dateText(n.at)}</small>
      </button>
    {:else}<p class="panel empty">通知はありません。</p>{/each}
  </div>
</div>

<style>
  .entry.bare {
    display: flex;
    flex-wrap: wrap;
    width: 100%;
    justify-content: space-between;
    padding: 16px 8px;
    border-radius: 0;
    border-bottom: 2px solid var(--line);
    text-align: left;
    font-size: var(--md);
    font-weight: 400;
  }
  .entry.unread {
    font-weight: 700;
  }
  .entry:hover {
    background: var(--surface);
  }
  .tag {
    background: var(--subtle);
    color: var(--accent);
  }
</style>
