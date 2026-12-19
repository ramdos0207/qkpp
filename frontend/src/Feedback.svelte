<script lang="ts">
  import { call, dateText, me, online, route } from './app'
  import { query } from './query'

  type Entry = { id: number; handle: string | null; message: string; at: number }
  $: inbox = $route[1] === 'admin'
  $: before = Number($route[2]) || undefined
  $: canRead = inbox && $me.admin
  $: entries = query<{ items: Entry[]; more: boolean }>('feedback.list', { before }, canRead)

  const limit = 2000
  let message = ''
  let sending = false
  let sent = false
  let error = ''
  $: content = message.trim()
  $: length = [...content].length
  $: canSend = $online && !sending && length > 0 && length <= limit

  async function send() {
    if (!canSend) return
    sending = true
    error = ''
    try {
      await call('feedback.add', { message: content })
      message = ''
      sent = true
    } catch (e) {
      error = (e as Error).message
    } finally {
      sending = false
    }
  }
</script>

<div class="page">
  {#if inbox}
    <div class="spread">
      <h1>フィードバック一覧</h1>
      <a href="#/feedback">送信フォームへ</a>
    </div>
    {#if !$me.admin}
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
  {:else}
    <div class="spread">
      <h1>フィードバック</h1>
      {#if $me.admin}<a href="#/feedback/admin">フィードバック一覧</a>{/if}
    </div>
    {#if sent}
      <p role="status">フィードバックを送信しました。ありがとうございます。</p>
      <div class="row">
        <a class="button" href="#/">ホームに戻る</a>
        <button on:click={() => (sent = false)}>続けて送る</button>
      </div>
    {:else}
      <form class="stack" on:submit|preventDefault={send}>
        <p>QK++へのご意見やご要望、不具合をお知らせください。</p>
        <div class="field">
          <div class="spread">
            <label for="feedback">内容</label>
            <small class="muted num" class:error={length > limit} id="count">
              {length} / {limit}文字
            </small>
          </div>
          <textarea
            id="feedback"
            rows="8"
            required
            aria-describedby="count privacy"
            aria-invalid={length > limit}
            disabled={sending}
            bind:value={message}
            on:input={() => (error = '')}></textarea>
        </div>
        <small class="muted" id="privacy">
          {#if $me.guest}
            ゲストとして送信します。
          {:else}
            ユーザーID（@{$me.handle}）と一緒に送信します。
          {/if}
          内容は管理者だけが閲覧できます。
        </small>
        {#if length > limit}
          <p class="error" role="alert">内容を{limit}文字以内にしてください。</p>
        {:else if error}
          <p class="error" role="alert">{error}</p>
        {:else if !$online}
          <p role="status">接続が戻ると送信できます。</p>
        {/if}
        <div>
          <button class="primary" disabled={!canSend}>{sending ? '送信中…' : '送信する'}</button>
        </div>
      </form>
    {/if}
  {/if}
</div>

<style>
  .page {
    max-width: 640px;
    margin-inline: auto;
  }
  small {
    font-weight: 400;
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
