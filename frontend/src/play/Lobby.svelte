<script lang="ts">
  import { Plus, RotateCw } from 'lucide-svelte'
  import { onDestroy } from 'svelte'
  import { call, online, me, revision, toast } from '../app'
  import { queueRefresh } from './refresh'
  import { takePlay } from './launch'
  import ImportPlay from './ImportPlay.svelte'
  import {
    accessLabels,
    clockLabel,
    roomName,
    enterRoom,
    roomEntry,
    create,
    quickBot,
    type Lobby,
    type Template,
    type Summary,
  } from './api'

  let state: Lobby = { online: 0, rooms: [] }
  let imported = takePlay()
  $: if (imported && imported.owner !== $me.id) imported = undefined
  let templates: Template[] = []
  let loaded = false
  let busy = false
  let filter: 'waiting' | 'playing' | 'mine' = 'waiting'
  let search = ''
  let failure = ''
  const queue = queueRefresh(fetchLobby)
  const refresh = queue.load
  onDestroy(queue.stop)

  $: if ($online) void refresh($revision)
  async function fetchLobby() {
    try {
      const [data, saved] = await Promise.all([
        call<Lobby>('play.lobby'),
        call<Template[]>('play.templates'),
      ])
      if (!queue.active) return
      state = data
      templates = saved
      failure = ''
      loaded = true
    } catch (e) {
      if (queue.active) failure = (e as Error).message
    }
  }
  async function run(action: () => Promise<unknown>) {
    if (busy || !$online) return
    busy = true
    try {
      await action()
    } catch (e) {
      toast((e as Error).message, true)
    } finally {
      busy = false
    }
  }
  function priority(row: Summary) {
    return row.myTurn
      ? 4
      : row.joined
        ? 3
        : row.invited
          ? 2
          : roomEntry(row).action === 'join'
            ? 1
            : 0
  }
  async function remove(t: Template) {
    if (!confirm('「' + t.name + '」をテンプレートから削除しますか？')) return
    await call('play.deleteTemplate', { template: t.id })
    await refresh()
  }
  let onlyAvailable = false
  $: ordered = [...state.rooms].sort((a, b) => priority(b) - priority(a))
  $: waiting = ordered.filter((r) => r.phase === 'waiting')
  $: playing = ordered.filter((r) => r.phase === 'playing')
  $: mine = ordered.filter((r) => r.joined || r.invited)
  $: available = waiting.filter((r) => roomEntry(r).action === 'join')
  $: selected =
    filter === 'waiting'
      ? onlyAvailable
        ? available
        : waiting
      : filter === 'playing'
        ? playing
        : mine
  $: list = selected.filter((r) =>
    [
      roomName(r),
      r.host,
      r.label,
      accessLabels[r.access],
      clockLabel(r.clock),
      r.ranked ? 'レート戦' : '',
      r.tournament ? '大会' : '',
      r.bots ? 'bot' : '',
    ]
      .join(' ')
      .toLowerCase()
      .includes(search.trim().toLowerCase()),
  )
</script>

<div class="page">
  <div class="spread">
    <div class="row">
      <h1>対局ロビー</h1>
      {#if loaded}<span class="tag">オンライン {state.online}人</span>{/if}
    </div>
    {#if !imported}<button
        class="primary"
        disabled={busy || !$online}
        on:click={() => run(() => create())}
      >
        <Plus size={20} />部屋を作る
      </button>{/if}
  </div>
  <nav class="row" aria-label="プレイ">
    <a href="#/events">大会</a>
    <a href="#/history">対局履歴・名局</a>
    <a href="#/rules">名前付きルール</a>
    <a href="#/learn">学習</a>
  </nav>
  {#if imported}
    <ImportPlay
      value={imported}
      rooms={waiting}
      {busy}
      {run}
      close={() => (imported = undefined)}
    />
  {/if}
  <div class="stack">
    <div class="tabs">
      <button class:active={filter === 'waiting'} on:click={() => (filter = 'waiting')}>
        開始前 {waiting.length}
      </button>
      <button class:active={filter === 'playing'} on:click={() => (filter = 'playing')}>
        対局中 {playing.length}
      </button>
      <button class:active={filter === 'mine'} on:click={() => (filter = 'mine')}>
        参加・招待 {mine.length}
      </button>
    </div>
    {#if filter === 'waiting' && (onlyAvailable || available.length < waiting.length)}
      <label class="check">
        <input
          type="checkbox"
          bind:checked={onlyAvailable}
        />今すぐ参加できる部屋だけ　{available.length}室
      </label>
    {/if}
    {#if state.rooms.length > 4 || search}
      <div class="tools">
        <input
          type="search"
          placeholder="部屋名・ホスト・ルールで絞り込み"
          bind:value={search}
          aria-label="部屋を絞り込み"
        />
        <button class="icon" title="更新" aria-label="更新" on:click={() => refresh()}>
          <RotateCw size={20} />
        </button>
      </div>
    {/if}
    {#if failure}
      <div class="row">
        <span class="error">{failure}</span><button on:click={() => refresh()}>再読み込み</button>
      </div>
    {:else if !loaded}
      <p class="empty">部屋を確認しています。</p>
    {:else if !list.length}
      <div class="panel empty">
        {#if search}一致する部屋がありません。検索語を変えてください。
        {:else if filter === 'mine'}参加中の部屋と招待された部屋がここに並びます。
        {:else if filter === 'playing'}対局中の部屋はありません。
        {:else if onlyAvailable}参加できる部屋はありません。絞り込みを解除すると、ほかの部屋を観戦できます。
        {:else}募集中の部屋はありません。部屋を作ると、待合室でフレンドやbotを招待できます。
        {/if}
      </div>
    {:else}
      <div class="rooms">
        {#each list as row (row.id)}
          {@const entry = roomEntry(row)}
          <article>
            <div>
              <div class="row">
                <h2>{roomName(row)}</h2>
                {#if row.paused}<span class="tag">休止中</span>{/if}
                {#if row.myTurn}<strong class="turn">あなたの手番</strong>
                {:else if row.joined}<span class="tag">参加中</span>
                {:else if row.invited}<span class="tag">招待</span>{/if}
                {#if entry.reason}<span class="tag">{entry.reason}</span>{/if}
              </div>
              <small class="muted">
                {row.title ? row.host + ' ・ ' : ''}{accessLabels[row.access]}{row.ranked
                  ? ' ・ レート戦'
                  : ''}{row.round > 1 ? ' ・ 第' + row.round + '局' : ''}
              </small>
            </div>
            <div>
              {row.label}{row.official ? '' : '（改変あり）'}
              {#if row.openHands}<span class="tag">手札公開</span>{/if}
              <div class="muted"><small>{clockLabel(row.clock)}</small></div>
            </div>
            <b class="num">
              {row.seats}{row.capacity ? '/' + row.capacity : ''}人{row.bots
                ? '（bot ' + row.bots + '）'
                : ''}
            </b>
            <button disabled={busy || !$online} on:click={() => run(() => enterRoom(row))}>
              {entry.label}
            </button>
          </article>
        {/each}
      </div>
    {/if}
  </div>

  {#if templates.length}
    <div class="stack">
      <h2>部屋テンプレート</h2>
      {#each templates as t (t.id)}
        <div class="spread">
          <div>
            <b>{t.name}</b><br /><small class="muted">
              {clockLabel(t.config.clock)} ・ bot {t.bots.length}人 ・ {accessLabels[
                t.config.access
              ]}
            </small>
          </div>
          <div class="row">
            <button
              disabled={busy || !$online}
              on:click={() => run(() => create({ template: t.id }))}
            >
              この設定で作る
            </button><button disabled={busy || !$online} on:click={() => run(() => remove(t))}>
              削除
            </button>
          </div>
        </div>
      {/each}
    </div>
  {/if}

  <div class="panel spread">
    <div>
      <h2>ひとりで対局</h2>
      <small class="muted">標準ルール・持ち時間なし</small>
    </div>
    <div class="row">
      <a href="#/learn/tutorial">遊び方を試す</a>
      <button disabled={busy || !$online} on:click={() => run(() => quickBot(1))}>
        入門botと対局
      </button>
      <button disabled={busy || !$online} on:click={() => run(() => quickBot(3))}>
        中級botと対局
      </button>
    </div>
  </div>
  {#if $me.guest}
    <small class="muted">
      ゲストとして参加中です。<a href="#/user">登録</a>すると、今日の記録を引き継げます。
    </small>
  {/if}
</div>

<style>
  nav {
    gap: 16px;
    font-size: var(--sm);
  }
  .turn {
    background: var(--tertiary);
    color: var(--on-tertiary);
    padding: 4px 8px;
    font-size: var(--xs);
    border-radius: var(--radius);
  }
  .tools {
    display: flex;
    gap: 8px;
    max-width: 480px;
  }
  article {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr) minmax(124px, auto) 96px;
    gap: 16px;
    align-items: center;
    padding: 16px 0;
    border-bottom: 2px solid var(--line);
  }
  article h2 {
    font-size: var(--md);
  }
  @media (max-width: 767px) {
    article {
      grid-template-columns: minmax(0, 1fr) auto;
      gap: 8px;
      font-size: var(--sm);
    }
    article > div:first-child {
      grid-column: 1/-1;
    }
    article > div:nth-child(2) {
      grid-column: 1;
    }
    article > button {
      grid-area: 2/2/4/3;
    }
  }
</style>
