<script lang="ts">
  import { Plus, RotateCw } from 'lucide-svelte'
  import { onDestroy, tick } from 'svelte'
  import { call, online, me, revision, toast } from '../app'
  import { queueRefresh } from './refresh'
  import { clearPlay, copyForPlay, receivedPlay } from './launch'
  import { openRuleEditor } from '../rules/launch'
  import { presetLabel, type Settings } from '../rules/types'
  import { seating } from './setup'
  import ImportPlay from './ImportPlay.svelte'
  import RuleGuide from './RuleGuide.svelte'
  import {
    accessLabels,
    clockLabel,
    roomName,
    enterRoom,
    roomEntry,
    create,
    quickBot,
    startTemplate,
    levels,
    type Lobby,
    type Room,
    type Template,
    type Summary,
  } from './api'

  let state: Lobby = { online: 0, rooms: [] }
  let imported = receivedPlay()
  type Preview = {
    event?: Room['eventPreset']
    title: string
    info: string
    settings: Settings
    seats: number
  }
  let preview: Preview | undefined
  $: if (imported && imported.owner !== $me.id) dismiss()
  function dismiss() {
    imported = undefined
    clearPlay()
  }
  let templates: Template[] = []
  let templateList: HTMLHeadingElement
  let templateSearch = ''
  $: matchingTemplates = templates.filter((t) =>
    [
      t.name,
      t.config.title,
      t.eventBundle?.preset.name ?? presetLabel(t.config.settings),
      clockLabel(t.config.clock),
      accessLabels[t.config.access],
      ...t.bots.map((n) => levels[n] + 'bot'),
    ]
      .join(' ')
      .toLowerCase()
      .includes(templateSearch.trim().toLowerCase()),
  )
  function quickTemplate(t: Template) {
    const cfg = t.config
    return (
      t.bots.length > 0 &&
      !cfg.ranked &&
      cfg.clock.mode !== 'correspondence' &&
      (cfg.first === null || cfg.first <= t.bots.length) &&
      !seating(cfg.settings, t.bots.length + 1, [], cfg.capacity).warning
    )
  }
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
  async function inspect(row: Summary) {
    // Reuse the delayed spectator view, even for a room in which I am seated.
    // Do not retain hands, chat, invitation credentials or the game log here.
    const room = await call<Room>('play.room', { id: row.id, spectator: true })
    if (!queue.active) return
    preview = {
      title: roomName(row),
      event: room.custom ? room.eventPreset : undefined,
      info: [
        accessLabels[room.config.access],
        clockLabel(room.config.clock),
        room.players.length + '人',
      ].join(' ・ '),
      settings: room.config.settings,
      seats: seating(room.config.settings, room.players.length, [], room.config.capacity).seats,
    }
  }
  function inspectTemplate(t: Template) {
    const bots = levels.slice(1).flatMap((level, i) => {
      const n = t.bots.filter((b) => b === i + 1).length
      return n ? [level + 'bot ' + n + '人'] : []
    })
    preview = {
      title: t.name,
      event: t.eventBundle?.preset,
      info: [
        accessLabels[t.config.access],
        clockLabel(t.config.clock),
        t.config.ranked ? 'レート戦' : '',
        ...bots,
      ]
        .filter(Boolean)
        .join(' ・ '),
      settings: t.config.settings,
      seats: seating(t.config.settings, t.bots.length + 1, [], t.config.capacity).seats,
    }
  }
  async function reuse(item: Preview) {
    if (imported && !confirm('ロビーに持ち込んだルールをこの設定に置き換えますか？')) return
    // Carry only the rules. In particular the title may contain the host's name.
    clearPlay()
    imported = copyForPlay(item.settings, '', item.seats)
    preview = undefined
    await tick()
    window.scrollTo(0, 0)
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
    <a href="#/rules">ルールとプリセット</a>
    <a href="#/learn">学習</a>
    {#if templates.length}
      <button
        class="link"
        on:click={() => {
          templateList.focus({ preventScroll: true })
          templateList.scrollIntoView({ block: 'start' })
        }}
      >
        テンプレート {templates.length}件
      </button>
    {/if}
  </nav>
  {#if imported}
    {#key imported}
      <ImportPlay value={imported} rooms={waiting} {busy} {run} close={dismiss} />
    {/key}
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
              <button
                class="link preview"
                disabled={busy || !$online}
                aria-label={row.label +
                  (row.official ? '' : '（改変あり）') +
                  ' ・ ' +
                  roomName(row) +
                  'のルールを見る'}
                on:click={() => run(() => inspect(row))}
              >
                {row.label}{row.official ? '' : '（改変あり）'}
              </button>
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
      <div class="spread">
        <h2 bind:this={templateList} tabindex="-1">部屋テンプレート</h2>
        {#if templates.length > 4 || templateSearch}
          <input
            type="search"
            aria-label="テンプレートを絞り込み"
            placeholder="名前・ルール・botで検索"
            bind:value={templateSearch}
          />
        {/if}
      </div>
      {#each matchingTemplates as t (t.id)}
        <div class="spread">
          <div>
            <div class="row">
              <b>{t.name}</b>
              <button
                class="link preview"
                aria-label={(t.eventBundle?.preset.name ?? presetLabel(t.config.settings)) +
                  ' ・ ' +
                  t.name +
                  'のテンプレートを確認'}
                on:click={() => inspectTemplate(t)}
              >
                {t.eventBundle?.preset.name ?? presetLabel(t.config.settings)}
              </button>
            </div>
            <small class="muted">
              {t.config.title ? t.config.title + ' ・ ' : ''}{clockLabel(t.config.clock)} ・ bot {t
                .bots.length}人 ・ {accessLabels[t.config.access]}{t.config.ranked
                ? ' ・ レート戦'
                : ''}{t.config.settings.openHands ? ' ・ 手札公開' : ''}
            </small>
          </div>
          <div class="row">
            {#if quickTemplate(t)}
              <button disabled={busy || !$online} on:click={() => run(() => startTemplate(t))}>
                botとすぐ対局
              </button>
            {/if}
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
      {:else}
        <p class="muted">一致するテンプレートがありません。検索語を変えてください。</p>
      {/each}
    </div>
  {/if}

  <div class="panel spread">
    <div>
      <h2>ひとりで対局</h2>
      <small class="muted">
        標準ルール・持ち時間なし　<a href="#/learn/tutorial">遊び方を試す</a>
      </small>
    </div>
    <div class="row strengths" role="group" aria-label="対局するbotの強さ">
      <small>botの強さ</small>
      {#each levels.slice(1) as level, i}
        <button
          disabled={busy || !$online}
          aria-label={level + 'botと対局'}
          on:click={() => run(() => quickBot(i + 1))}
        >
          {level}
        </button>
      {/each}
    </div>
  </div>
  {#if $me.guest}
    <small class="muted">
      ゲストとして参加中です。<a href="#/user">登録</a>すると、今日の記録を引き継げます。
    </small>
  {/if}
</div>

{#if preview?.event}
  <dialog open class="stack" aria-label="プリセット">
    <h2>{preview.event.name}</h2>
    <p>{preview.info}</p>
    <p>
      操作　{preview.event.actions
        .map((a) => (typeof a.label === 'string' ? a.label : a.id))
        .join(' ・ ')}
    </p>
    <button on:click={() => (preview = undefined)}>閉じる</button>
  </dialog>
{:else if preview}
  {@const item = preview}
  <RuleGuide settings={item.settings} title={item.title} close={() => (preview = undefined)}>
    <small slot="context" class="muted">{item.info}</small>
    <div class="row">
      <button class="primary" on:click={() => reuse(item)}>このルールで遊ぶ</button>
      <button
        on:click={() =>
          openRuleEditor(item.settings, 'trial', presetLabel(item.settings), item.seats)}
      >
        試し対局
      </button>
      <button
        on:click={() =>
          openRuleEditor(item.settings, 'edit', presetLabel(item.settings), item.seats)}
      >
        複製して編集
      </button>
    </div>
    <small class="muted">ルールのコピーを使います。元の部屋には参加しません。</small>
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
