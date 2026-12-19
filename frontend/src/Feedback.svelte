<script lang="ts">
  import { onMount, tick } from 'svelte'
  import { X } from 'lucide-svelte'
  import { call, feedbackOpen, me, online, route } from './app'

  const limit = 2000
  let dialog: HTMLDialogElement
  let field: HTMLTextAreaElement
  let done: HTMLButtonElement
  let message = ''
  let sending = false
  let sent = false
  let error = ''
  $: content = message.trim()
  $: length = [...content].length
  $: canSend = $online && !sending && length > 0 && length <= limit

  onMount(() => {
    dialog.showModal()
    field.focus()
  })

  async function another() {
    sent = false
    await tick()
    field.focus()
  }

  async function send() {
    if (!canSend) return
    sending = true
    error = ''
    try {
      await call('feedback.add', { message: content })
      message = ''
      sent = true
      await tick()
      done?.focus()
    } catch (e) {
      error = (e as Error).message
    } finally {
      sending = false
    }
  }
</script>

<dialog
  closedby="any"
  bind:this={dialog}
  aria-labelledby="feedback-title"
  on:close={() => feedbackOpen.set(false)}
>
  <div class="stack">
    <div class="spread">
      <h2 id="feedback-title">フィードバック</h2>
      {#if !sent}
        <button class="bare" aria-label="閉じる" on:click={() => dialog.close()}>
          <X size={24} />
        </button>
      {/if}
    </div>
    {#if sent}
      <p role="status">フィードバックを送信しました。ありがとうございます。</p>
      <div class="row">
        <button class="primary" bind:this={done} on:click={() => dialog.close()}>閉じる</button>
        <button on:click={another}>続けて送る</button>
      </div>
    {:else}
      <form class="stack" on:submit|preventDefault={send}>
        <p>QK++へのご意見やご要望、不具合をお知らせください。</p>
        <div class="field">
          <div class="spread">
            <label for="feedback">内容</label>
            <small class="muted num" class:error={length > limit} id="feedback-count">
              {length} / {limit}文字
            </small>
          </div>
          <textarea
            id="feedback"
            bind:this={field}
            rows="6"
            required
            aria-describedby="feedback-count feedback-privacy"
            aria-invalid={length > limit}
            disabled={sending}
            bind:value={message}
            on:input={() => (error = '')}></textarea>
        </div>
        <small class="muted" id="feedback-privacy">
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
        <div class="spread">
          <button class="primary" disabled={!canSend}>{sending ? '送信中…' : '送信する'}</button>
          {#if $me.admin && $route[0] !== 'feedback'}
            <a href="#/feedback/admin">フィードバック一覧</a>
          {/if}
        </div>
      </form>
    {/if}
  </div>
</dialog>

<style>
  dialog {
    width: 560px;
  }
  small {
    font-weight: 400;
  }
</style>
