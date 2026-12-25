<script lang="ts">
  import { tick, untrack } from 'svelte'
  import { SendHorizontal } from '@lucide/svelte'
  import { cached, me, prefs, remember } from '../app'
  import type { Message, Send, Room } from './api'

  interface Props {
    room: Room
    send: Send
    overlay?: boolean
    messages: Message[]
    busy: boolean
  }

  let { room, send, overlay = false, messages, busy }: Props = $props()
  const key = untrack(() => 'chat.' + room.id + '.' + $me.id)
  let override = $state(cached<boolean | null>(key, null))
  let body = $state('')
  type Outgoing = { text: string; uid: string; after: number }
  let outgoing = $state.raw<Outgoing>()
  let log = $state<HTMLDivElement>()!
  let unread = $state(false)
  let previous = $state(0)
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
  // A server can persist a message just before the socket drops. Recognize
  // that message in the refreshed history without erasing a newer draft.
  function checkDelivery(draft: Outgoing | undefined, history: Message[]) {
    if (
      draft &&
      history.some((m) => m.uid === draft.uid && m.at > draft.after && m.body === draft.text.trim())
    ) {
      delivered(draft)
    }
  }
  function delivered(draft: Outgoing) {
    if (outgoing !== draft) return
    outgoing = undefined
    if (body === draft.text) body = ''
    down()
  }
  async function submit() {
    if (room.me == null || !body.trim() || busy) return
    const uid = room.players[room.me].uid
    const after = Math.max(0, ...messages.filter((m) => m.uid === uid).map((m) => m.at))
    const draft = { text: body, uid, after }
    outgoing = draft
    if (await send('chat', { body })) delivered(draft)
  }
  const muted = $derived(override ?? $prefs.hideChat)
  const shared = $derived(room.config.ranked || room.tournament)
  $effect(() => {
    checkDelivery(outgoing, messages)
  })
  $effect(() => {
    if (log && messages.length && messages[messages.length - 1].at !== previous)
      void update(messages[messages.length - 1].at)
  })
</script>

{#if !overlay || (!muted && messages.length)}
  <div class="chat">
    {#if !overlay}
      <div class="spread">
        <h2>チャット</h2>
        {#if room.me == null}<small class="muted">閲覧のみ</small>{/if}
        {#if !muted && unread}<button class="link" onclick={down}>新着を表示</button>{/if}
        <button
          class="link"
          onclick={() => {
            override = !muted === $prefs.hideChat ? null : !muted
            remember(key, override)
            previous = 0
          }}
        >
          {muted ? '表示' : '非表示'}
        </button>
      </div>
    {/if}
    {#if !muted}
      <div class="messages" bind:this={log} role="log" aria-label="チャットの履歴">
        {#each messages as m}
          <p><strong>{m.name}</strong> {m.body}</p>
        {:else}
          <p class="muted">
            {shared ? 'メッセージはまだありません。' : 'メッセージは参加者にだけ届きます。'}
          </p>
        {/each}
      </div>
      {#if room.me != null}
        {#if shared}<small class="muted">観戦者にもメッセージが表示されます。</small>{/if}
        <form
          onsubmit={(event) => {
            event.preventDefault()
            submit()
          }}
        >
          <input
            aria-label="メッセージ"
            bind:value={body}
            oninput={() => (outgoing = undefined)}
            placeholder="メッセージ"
            maxlength="280"
          />
          <button class="icon" aria-label="送信" title="送信" disabled={!body.trim() || busy}>
            <SendHorizontal size={20} />
          </button>
        </form>
      {/if}
    {/if}
  </div>
{/if}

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
</style>
