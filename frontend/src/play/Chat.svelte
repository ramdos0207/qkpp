<script lang="ts">
  import { tick } from 'svelte'
  import { SendHorizontal } from 'lucide-svelte'
  import type { Message, Send } from './api'

  export let send: Send
  export let messages: Message[]
  export let busy: boolean
  let body = ''
  let log: HTMLDivElement
  let unread = false
  let previous = 0
  const stamps = ['よろしくお願いします', 'ナイス！', 'ありがとうございます', 'お疲れさまでした']
  $: if (log && messages.length && messages[messages.length - 1].at !== previous)
    void update(messages[messages.length - 1].at)
  async function update(last: number) {
    const auto = !previous || log.scrollTop + log.clientHeight >= log.scrollHeight - 32
    previous = last
    await tick()
    if (auto) down()
    else unread = true
  }
  function down() {
    if (log) log.scrollTop = log.scrollHeight
    unread = false
  }
  async function submit() {
    if (!body.trim() || busy) return
    const text = body
    if (await send('chat', { body: text })) {
      if (text === body) body = ''
      down()
    }
  }
</script>

<div class="chat">
  <div class="spread">
    <h2>チャット</h2>
    {#if unread}<button class="link" on:click={down}>新着を表示</button>{/if}
  </div>
  <div class="messages" bind:this={log} role="log" aria-label="チャットの履歴">
    {#each messages as m}
      <p><strong>{m.name}</strong> {m.body}</p>
    {:else}
      <p class="muted">メッセージは参加者にだけ届きます。</p>
    {/each}
  </div>
  <form on:submit|preventDefault={submit}>
    <input aria-label="メッセージ" bind:value={body} placeholder="メッセージ" maxlength="280" />
    <button class="icon" aria-label="送信" title="送信" disabled={!body.trim() || busy}>
      <SendHorizontal size={20} />
    </button>
  </form>
  <details>
    <summary>スタンプ</summary>
    <div class="row">
      {#each stamps as stamp}
        <button disabled={busy} on:click={() => send('chat', { body: stamp })}>{stamp}</button>
      {/each}
    </div>
  </details>
</div>

<style>
  .chat {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 8px;
    font-size: var(--sm);
  }
  .messages {
    overflow-y: auto;
    max-height: 192px;
    min-height: 64px;
    padding: 12px;
    border-radius: var(--radius);
    background: var(--surface);
    overscroll-behavior: contain;
  }
  .messages p + p {
    margin-top: 4px;
  }
  h2 {
    font-size: var(--md);
  }
  form {
    display: flex;
    gap: 8px;
  }
  summary {
    padding-block: 4px;
  }
  details button {
    min-height: 32px;
    padding: 4px 8px;
  }
</style>
