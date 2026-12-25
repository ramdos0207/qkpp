<script lang="ts">
  import { tick } from 'svelte'
  import { dateText } from '../app'
  import { mutate } from '../query'
  import type { EventDetail } from './model'

  let { event }: { event: EventDetail } = $props()
  let body = $state('')
  let sending = $state(false)
  let log = $state<HTMLDivElement>()
  let last = $state(0)
  $effect(() => {
    const at = event.chat?.at(-1)?.at
    if (!log || !at || at === last) return
    const follow = !last || log.scrollTop + log.clientHeight >= log.scrollHeight - 32
    last = at
    if (follow)
      void tick().then(() => {
        if (log) log.scrollTop = log.scrollHeight
      })
  })
  async function submit() {
    const message = body.trim()
    if (!message || sending) return
    sending = true
    if ((await mutate('events.chat', { id: event.id, body: message })) && body.trim() === message)
      body = ''
    sending = false
  }
</script>

<section class="stack">
  <div class="row">
    <h2>大会チャット</h2>
    <small class="muted">参加者と主催者のみ</small>
  </div>
  <div bind:this={log} role="log" aria-label="大会チャットの履歴">
    {#each event.chat ?? [] as message}
      <p>
        <strong>{message.user.name}</strong>
        <small class="muted">{dateText(message.at)}</small>　{message.body}
      </p>
    {:else}<p class="muted">メッセージはまだありません。</p>{/each}
  </div>
  {#if event.status === 'open' || event.status === 'playing'}
    <form
      class="row"
      onsubmit={(e) => {
        e.preventDefault()
        submit()
      }}
    >
      <input
        aria-label="大会へのメッセージ"
        placeholder="メッセージ"
        maxlength="280"
        bind:value={body}
      />
      <button disabled={sending || !body.trim()}>送信</button>
    </form>
  {/if}
</section>

<style>
  [role='log'] {
    max-height: 12rem;
    overflow-y: auto;
    background: var(--surface);
    padding: 12px;
    border-radius: var(--radius);
  }
  input {
    flex: 1;
    min-width: 0;
  }
  section {
    gap: 8px;
  }
</style>
