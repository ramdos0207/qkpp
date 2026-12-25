<script lang="ts">
  import { onMount, tick } from 'svelte'
  import { X } from '@lucide/svelte'
  import { call, feedbackOpen, me, online, route } from './app'

  const limit = 2000
  let dialog = $state<HTMLDialogElement>()!
  let field = $state<HTMLTextAreaElement>()!
  let done = $state<HTMLButtonElement>()!
  let message = $state('')
  let sending = $state(false)
  let sent = $state(false)
  let error = $state('')
  const content = $derived(message.trim())
  const length = $derived([...content].length)
  const canSend = $derived($online && !sending && length > 0 && length <= limit)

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
  onclose={() => feedbackOpen.set(false)}
>
  <div class="stack">
    <div class="spread">
      <h2 id="feedback-title">フィードバック</h2>
      {#if !sent}
        <button class="bare" aria-label="閉じる" onclick={() => dialog.close()}>
          <X size={24} />
        </button>
      {/if}
    </div>
    {#if sent}
      <p role="status">フィードバックを送信しました。ありがとうございます。</p>
      <div class="row">
        <button class="primary" bind:this={done} onclick={() => dialog.close()}>閉じる</button>
        <button onclick={another}>続けて送る</button>
      </div>
    {:else}
      <form
        class="stack"
        onsubmit={(event) => {
          event.preventDefault()
          send()
        }}
      >
        <div class="field">
          <label class="sr-only" for="feedback">内容</label>
          <textarea
            id="feedback"
            bind:this={field}
            rows="6"
            required
            aria-describedby="feedback-count feedback-privacy"
            aria-invalid={length > limit}
            disabled={sending}
            bind:value={message}
            oninput={() => (error = '')}></textarea>
          <small class="muted num count" class:error={length > limit} id="feedback-count">
            {length} / {limit}文字
          </small>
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
  .count {
    justify-self: end;
  }
</style>
