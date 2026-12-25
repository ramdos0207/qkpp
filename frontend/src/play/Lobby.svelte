<script lang="ts">
  import { Plus, RotateCw } from '@lucide/svelte'
  import { onDestroy, tick } from 'svelte'
  import { call, online, me, lobbyRevision, toast } from '../app'
  import { queueRefresh } from './refresh'
  import { clearPlay, copyForPlay, openPlay, receivedPlay } from './launch'
  import { playCards } from '../destinations'
  import PageCards from '../PageCards.svelte'
  import Templates from './Templates.svelte'
  import { openRuleEditor } from '../rules/launch'
  import { openHandsLabel, presetLabel, type Settings } from '../rules/types'
  import { soloLabel } from './bots'
  import { seating } from './setup'
  import ImportPlay from './ImportPlay.svelte'
  import RuleGuide from './RuleGuide.svelte'
  import {
    accessLabels,
    clockLabel,
    ratedBotGame,
    roomName,
    enterRoom,
    roomEntry,
    create,
    quickBot,
    botLevels,
    templateBot,
    type Lobby,
    type Room,
    type Template,
    type Summary,
  } from './api'

  interface Props {
    templatePage: boolean
  }

  let { templatePage }: Props = $props()

  let lobby: Lobby = $state({ online: 0, rooms: [] })
  let imported = $state(receivedPlay())
  type Preview = {
    event?: Room['eventPreset']
    title: string
    info: string
    settings: Settings
    seats: number
  }
  let preview = $state<Preview>()
  function dismiss() {
    imported = undefined
    clearPlay()
  }
  let loaded = $state(false)
  let busy = $state(false)
  let filter: 'waiting' | 'playing' | 'mine' = $state('waiting')
  let search = $state('')
  let failure = $state('')
  const queue = queueRefresh(fetchLobby)
  const refresh = queue.load
  onDestroy(queue.stop)

  async function fetchLobby() {
    try {
      const data = await call<Lobby>('play.lobby')
      if (!queue.active) return
      lobby = data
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
  async function inspect(row: Summary) {
    // Request the spectator view, even for a room in which I am seated.
    // Do not retain hands, chat, invitation credentials or the game log here.
    const room = await call<Room>('play.room', { id: row.id, spectator: true })
    if (!queue.active) return
    preview = {
      title: roomName(row),
      event: room.custom ? room.eventPreset : undefined,
      info: [
        accessLabels[room.config.access],
        clockLabel(room.config.clock, ratedBotGame(room)),
        room.players.length + '人',
        room.config.spectatorHands ? '観戦者に手札を公開' : '',
      ]
        .filter(Boolean)
        .join(' ・ '),
      settings: room.config.settings,
      seats: seating(room.config.settings, room.players.length).seats,
    }
  }
  function inspectTemplate(t: Template) {
    const names = t.bots.map((_, i) => templateBot(t, i))
    const bots = [...new Set(names)].map(
      (name) => name + ' ' + names.filter((n) => n === name).length + '人',
    )
    preview = {
      title: t.name,
      event: t.eventBundle?.preset,
      info: [
        accessLabels[t.config.access],
        clockLabel(t.config.clock),
        t.config.ranked ? 'レート戦' : '',
        t.config.spectatorHands ? '観戦者に手札を公開' : '',
        ...bots,
      ]
        .filter(Boolean)
        .join(' ・ '),
      settings: t.config.settings,
      seats: seating(t.config.settings, t.bots.length + 1).seats,
    }
  }
  async function reuse(item: Preview) {
    if (templatePage) {
      openPlay($state.snapshot(item.settings), '', item.seats)
      return
    }
    if (imported && !confirm('ロビーに持ち込んだルールをこの設定に置き換えますか？')) return
    // Carry only the rules. In particular the title may contain the host's name.
    clearPlay()
    imported = copyForPlay($state.snapshot(item.settings), '', item.seats)
    preview = undefined
    await tick()
    window.scrollTo(0, 0)
  }
  let onlyAvailable = $state(false)
  $effect(() => {
    if (imported && imported.owner !== $me.id) dismiss()
  })
  $effect(() => {
    if ($online && !templatePage) void refresh($lobbyRevision)
  })
  const ordered = $derived(lobby.rooms.slice().sort((a, b) => priority(b) - priority(a)))
  const waiting = $derived(ordered.filter((r) => r.phase === 'waiting'))
  const playing = $derived(ordered.filter((r) => r.phase === 'playing' && !r.paused))
  const mine = $derived(ordered.filter((r) => r.joined || r.invited))
  const available = $derived(waiting.filter((r) => roomEntry(r).action === 'join'))
  const selected = $derived(
    filter === 'waiting'
      ? onlyAvailable
        ? available
        : waiting
      : filter === 'playing'
        ? playing
        : mine,
  )
  const list = $derived(
    selected.filter((r) =>
      [
        roomName(r),
        r.host,
        r.label,
        accessLabels[r.access],
        clockLabel(r.clock, ratedBotGame(r)),
        r.ranked ? 'レート戦' : '',
        r.tournament ? '大会' : '',
        r.bots ? 'bot' : '',
      ]
        .join(' ')
        .toLowerCase()
        .includes(search.trim().toLowerCase()),
    ),
  )
</script>

{#if templatePage}
  <Templates {busy} {run} {inspectTemplate} />
{:else}
  <div class="page">
    <PageCards label="プレイ" pages={playCards} />
    <div class="spread">
      <div class="row">
        <h1>対局ロビー</h1>
        {#if loaded}<small class="muted">オンライン {lobby.online}人</small>{/if}
      </div>
      <div class="row">
        <a class="templates" href="#/play/templates">部屋テンプレート</a>
        {#if !imported}
          <button class="primary" disabled={busy || !$online} onclick={() => run(() => create())}>
            <Plus size={20} />部屋を作る
          </button>
        {/if}
      </div>
    </div>
    {#if imported}
      {#key imported}
        <ImportPlay value={imported} rooms={waiting} {busy} {run} close={dismiss} />
      {/key}
    {/if}
    <div class="panel spread">
      <div>
        <h2>一人で対局</h2>
        <small class="muted">
          標準ルール・{soloLabel($me.guest)}　<a href="#/learn/tutorial">遊び方を試す</a>
        </small>
      </div>
      <div class="row strengths" role="group" aria-label="対局する公式bot">
        <small>公式bot</small>
        {#each botLevels() as level, i}
          <button
            disabled={busy || !$online}
            aria-label={level + 'のbotと対局'}
            onclick={() => run(() => quickBot(i + 1))}
          >
            {level}
          </button>
        {/each}
      </div>
    </div>
    <div class="stack">
      <div class="tabs">
        <button class:active={filter === 'waiting'} onclick={() => (filter = 'waiting')}>
          開始前 {waiting.length}
        </button>
        <button class:active={filter === 'playing'} onclick={() => (filter = 'playing')}>
          対局中 {playing.length}
        </button>
        <button class:active={filter === 'mine'} onclick={() => (filter = 'mine')}>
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
      {#if ordered.length > 4 || search}
        <div class="tools">
          <input
            type="search"
            placeholder="部屋名・ホスト・ルールで絞り込み"
            bind:value={search}
            aria-label="部屋を絞り込み"
          />
          <button class="icon" title="更新" aria-label="更新" onclick={() => refresh()}>
            <RotateCw size={20} />
          </button>
        </div>
      {/if}
      {#if failure}
        <div class="row">
          <span class="error">{failure}</span><button onclick={() => refresh()}>再読み込み</button>
        </div>
      {:else if !loaded}
        <p class="empty">部屋を確認しています。</p>
      {:else if !list.length}
        <div class="panel empty">
          {#if search}一致する部屋がありません。
          {:else if filter === 'mine'}参加・招待された部屋はありません。
          {:else if filter === 'playing'}対局中の部屋はありません。
          {:else if onlyAvailable}参加できる部屋はありません。
          {:else}募集中の部屋はありません。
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
                  {#if row.myTurn}<strong class="status-dot">あなたの手番</strong>
                  {:else if row.joined}<span class="tag">参加中</span>
                  {:else if row.invited}<span class="tag">招待</span>{/if}
                </div>
                <small class="muted">
                  {row.title ? row.host + ' ・ ' : ''}{accessLabels[row.access]}{row.ranked
                    ? ' ・ レート戦'
                    : ''}{row.round > 1 ? ' ・ 第' + row.round + '局' : ''}{entry.reason
                    ? ' ・ ' + entry.reason
                    : ''}
                </small>
              </div>
              <div>
                <button
                  class="link preview"
                  disabled={busy || !$online}
                  aria-label={row.label +
                    (row.official ? '' : '（改変あり）') +
                    ' ・ ' +
                    roomName(row) +
                    'のルールを見る'}
                  onclick={() => run(() => inspect(row))}
                >
                  {row.label}{row.official ? '' : '（改変あり）'}
                </button>
                <div class="muted">
                  <small>
                    {clockLabel(row.clock, ratedBotGame(row))}{row.openHands
                      ? ' ・ ' + openHandsLabel
                      : row.spectatorHands
                        ? ' ・ 観戦者に手札を公開'
                        : ''}
                  </small>
                </div>
              </div>
              <b class="num">
                {row.seats}{row.capacity ? '/' + row.capacity : ''}人{row.bots
                  ? '（bot ' + row.bots + '）'
                  : ''}
              </b>
              <button disabled={busy || !$online} onclick={() => run(() => enterRoom(row))}>
                {entry.label}
              </button>
            </article>
          {/each}
        </div>
      {/if}
    </div>

    {#if $me.guest}
      <small class="muted">
        ゲストとして参加中です。<a href="#/user">登録</a>すると、今日の記録を引き継げます。
      </small>
    {/if}
  </div>
{/if}

{#if preview}
  {@const item = preview}
  <RuleGuide
    settings={item.settings}
    event={item.event}
    title={item.title}
    close={() => (preview = undefined)}
  >
    {#snippet context()}
      <small class="muted">{item.info}</small>
    {/snippet}
    {#if !item.event}
      <div class="row">
        <button class="primary" onclick={() => reuse(item)}>このルールで遊ぶ</button>
        <button
          onclick={() =>
            openRuleEditor(
              $state.snapshot(item.settings),
              'trial',
              presetLabel(item.settings),
              item.seats,
            )}
        >
          試し対局
        </button>
        <button
          onclick={() =>
            openRuleEditor(
              $state.snapshot(item.settings),
              'edit',
              presetLabel(item.settings),
              item.seats,
            )}
        >
          複製して編集
        </button>
      </div>
      <small class="muted">ルールのコピーを使います。元の部屋には参加しません。</small>
    {/if}
  </RuleGuide>
{/if}

<style>
  button.preview {
    text-align: start;
    line-height: 1.7;
  }
  .strengths button {
    flex-grow: 1;
    padding-inline: 12px;
  }
  .templates {
    font-size: var(--sm);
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
    .strengths {
      width: 100%;
      gap: 4px;
    }
    .strengths small {
      flex-basis: 100%;
    }
    .strengths button {
      padding-inline: 8px;
    }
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
