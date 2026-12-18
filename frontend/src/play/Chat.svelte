<script lang="ts">
  import { tick } from 'svelte'
  import { SendHorizontal } from 'lucide-svelte'
  import { call, cached, me, prefs, remember, toast } from '../app'
  import type { Message, Send, Room } from './api'

  export let room: Room
  export let send: Send
  export let overlay = false
  const key = 'chat.' + room.id + '.' + $me.id
  let override = cached<boolean | null>(key, null)
  $: muted = override ?? $prefs.hideChat
  $: shared = room.config.ranked || room.tournament
  let report = false
  let reason = ''
  let target = ''
  let reporting = false
  $: others = room.players.filter((p) => !p.level && p.uid !== $me.id)
  async function submitReport() {
    if (busy || !target || !reason.trim() || reporting) return
    reporting = true
    try {
      await call('reports.add', { id: target, room: room.id, reason })
      toast('運営に通報しました。')
      reason = ''
      target = ''
      report = false
    } catch (e) {
      toast((e as Error).message, true)
    } finally {
      reporting = false
    }
  }
  export let messages: Message[]
  export let busy: boolean
  let body = ''
  type Outgoing = { text: string; uid: string; after: number }
  let outgoing: Outgoing | undefined
  let log: HTMLDivElement
  let unread = false
  let previous = 0
  const stamps = ['よろしくお願いします', 'ナイス！', 'ありがとうございます', 'お疲れさまでした']
  $: checkDelivery(outgoing, messages)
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
</script>

{#if !overlay || (!muted && messages.length)}
  <div class="chat">
    {#if !overlay}
      <div class="spread">
        <h2>チャット</h2>
        {#if room.me == null}<small class="muted">閲覧のみ</small>{/if}
        {#if !muted && unread}<button class="link" on:click={down}>新着を表示</button>{/if}
        <button
          class="link"
          on:click={() => {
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
        <form on:submit|preventDefault={submit}>
          <input
            aria-label="メッセージ"
            bind:value={body}
            on:input={() => (outgoing = undefined)}
            placeholder="メッセージ"
            maxlength="280"
          />
          <button class="icon" aria-label="送信" title="送信" disabled={!body.trim() || busy}>
            <SendHorizontal size={20} />
          </button>
        </form>
        <details>
          <summary>スタンプ</summary>
          <div class="row">
            {#each stamps as stamp}
              <button disabled={busy} on:click={() => send('chat', { body: stamp })}>
                {stamp}
              </button>
            {/each}
          </div>
        </details>
      {/if}
    {/if}
    {#if !overlay && !$me.guest && others.length}
      <details bind:open={report}>
        <summary>対局者を通報</summary>
        <form class="report" on:submit|preventDefault={submitReport}>
          <select bind:value={target} aria-label="通報する人" required>
            <option value="" disabled>プレイヤーを選択</option>
            {#each others as p}<option value={p.uid}>{p.name}</option>{/each}
          </select>
          <textarea
            aria-label="通報理由"
            bind:value={reason}
            maxlength="500"
            required
            placeholder="状況を説明してください"></textarea>
          <button class="danger" disabled={busy || !target || !reason.trim() || reporting}>
            運営に通報
          </button>
        </form>
      </details>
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
  .report {
    flex-direction: column;
    padding-block: 8px;
  }
  summary {
    padding-block: 4px;
  }
  details button {
    min-height: 32px;
    padding: 4px 8px;
  }
</style>
