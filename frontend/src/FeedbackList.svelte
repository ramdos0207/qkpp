<script lang="ts">
  import { dateText, feedbackOpen, me, route } from './app'
  import { query } from './query'
  import UserHeader from './UserHeader.svelte'

  type Entry = { id: number; handle: string | null; message: string; at: number }
  const before = $derived(Number($route[2]) || undefined)
  const canRead = $derived($me.admin)
  const entries = $derived(
    query<{ items: Entry[]; more: boolean }>('feedback.list', { before }, canRead),
  )
</script>

<div class="page">
  {#if canRead}<UserHeader active="feedback/admin" />{/if}
  <section class="page feedback">
    <div class={canRead ? 'row' : 'spread'}>
      {#if !canRead}<h1>フィードバック一覧</h1>{/if}
      <button aria-haspopup="dialog" onclick={() => feedbackOpen.set(true)}>
        送信フォームを開く
      </button>
    </div>
    {#if !canRead}
      <p>このページは管理者だけが閲覧できます。</p>
    {:else if $entries.error}
      <p class="error" role="alert">{$entries.error}</p>
    {:else if !$entries.data}
      <p class="empty" role="status">読み込み中…</p>
    {:else}
      {#if before}<a href="#/feedback/admin">最新の投稿に戻る</a>{/if}
      {#each $entries.data.items as entry (entry.id)}
        <article>
          <div class="spread">
            {#if entry.handle}
              <a href={'#/user/' + entry.handle}>@{entry.handle}</a>
            {:else}
              <b>{entry.handle === null ? 'ゲスト' : '退会したユーザー'}</b>
            {/if}
            <small class="muted num">{dateText(entry.at)}</small>
          </div>
          <p>{entry.message}</p>
        </article>
      {:else}
        <p class="empty panel">フィードバックはありません。</p>
      {/each}
      {#if $entries.data.more}
        <a class="button" href={'#/feedback/admin/' + $entries.data.items.at(-1)?.id}>
          以前の投稿を見る
        </a>
      {/if}
    {/if}
  </section>
</div>

<style>
  .feedback {
    max-width: 640px;
  }
  article {
    border-bottom: 2px solid var(--line);
    padding-bottom: 24px;
  }
  article p {
    margin-top: 8px;
    white-space: pre-wrap;
  }
</style>
