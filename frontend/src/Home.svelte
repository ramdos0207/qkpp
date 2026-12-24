<script lang="ts">
  import { features } from './features'
  import { ArrowRight, ChevronRight, Plus, Search } from 'lucide-svelte'
  import {
    me,
    prefs,
    online,
    lobbyRevision,
    go,
    toast,
    cached,
    remember,
    feedbackOpen,
  } from './app'
  import { linkDefaults, selectedLinks } from './destinations'
  import { openHandsLabel, preset, presets } from './rules/types'
  import {
    type Summary,
    type Lobby,
    create,
    roomEntry,
    roomEnabled,
    enterRoom,
    solo,
    roomName,
    clockLabel,
    ratedBotGame,
  } from './play/api'
  import { call, jstDay } from './app'
  import { onDestroy } from 'svelte'
  import { queueRefresh } from './play/refresh'
  import { ulam } from './stats/model'
  import BotSelect from './play/BotSelect.svelte'
  import { profiles, soloLabel } from './play/bots'
  import Card from './Card.svelte'
  import Updates from './Updates.svelte'

  let lobby: Lobby = { online: 0, rooms: [] }
  let busy = false
  let loaded = false
  let input = ''
  let opponent = profiles[cached('level', 2) - 1]?.id ?? 'easy'
  let daily = ''
  let puzzle: { title: string; solved: boolean } | undefined
  let collected = 0
  const stars = new Map(
    (features.stats ? ulam(11) : []).map(({ x, y, n }) => [x + 11 * y, Number(n)]),
  )
  let illuminated = new Set<number>()
  const queue = queueRefresh(refresh)
  onDestroy(queue.stop)
  let lastRead = 0
  let date = -1
  let lastUser = ''
  $: if ($online) void queue.load($lobbyRevision)
  async function refresh() {
    try {
      const state = await call<Lobby>('play.lobby')
      if (!queue.active) return
      lobby = state
      loaded = true
      if (!features.stats && !features.learn) return
      if (date === $jstDay && lastUser === $me.id && Date.now() - lastRead < 5000) return
      const [profile, catalog] = await Promise.all([
        features.stats ? call('stats.profile') : undefined,
        features.learn ? call('learn.catalog', { dailyOnly: true }) : undefined,
      ])
      if (!queue.active) return
      date = $jstDay
      lastRead = Date.now()
      lastUser = $me.id
      if (profile) {
        collected = profile.count
        illuminated = new Set<number>(profile.sky ?? [])
      }
      if (catalog) {
        daily = catalog.today
        puzzle = catalog.items.find((item: { id: string }) => item.id === daily)
      }
    } catch (e) {
      if (queue.active) toast((e as Error).message, true)
    }
  }
  async function run(fn: () => Promise<void>) {
    if (busy) return
    busy = true
    try {
      await fn()
    } catch (e) {
      toast((e as Error).message, true)
    } finally {
      busy = false
    }
  }
  function bot() {
    const profile = profiles.find((p) => p.id === opponent)
    if (profile) remember('level', profile.level)
    void run(() => solo(preset($prefs.botPreset), opponent, $prefs.botSeats))
  }
  $: links = selectedLinks($prefs.homeLinks)
  $: rooms = lobby.rooms
    .filter((r) => !r.paused && roomEnabled(r))
    .sort((a, b) => priority(b) - priority(a))
  function priority(r: Summary) {
    return r.myTurn ? 5 : r.joined ? 4 : r.invited ? 3 : roomEntry(r).action === 'join' ? 2 : 1
  }
  function lookup() {
    const value = input.trim()
    if (!value) go('/math')
    else go('/math/lookup/' + encodeURIComponent(value))
  }
</script>

<Updates disabled={busy} />
<div class="home">
  <section class="hero">
    <div class="headline">
      <h1>素数大富豪</h1>
      <div class="row">
        <button class="create" disabled={!$online || busy} on:click={() => run(() => create())}>
          <Plus size={20} />部屋を作る
        </button>
        {#if features.learn}<a href="#/learn/tutorial" class="button how">遊び方</a>{/if}
      </div>
    </div>
    <div class="art" aria-hidden="true">
      <svg viewBox="0 0 500 240" width="500" height="240">
        <ellipse cx="270" cy="220" rx="304" ry="190" />
        <ellipse cx="270" cy="220" rx="316" ry="202" />
      </svg>
      <div class="fan">
        {#each ['5c', '7h', 'Qs', 'Kd'] as card, i}
          <div style:--a={-27 + i * 18 + 'deg'}><Card {card} size={100} /></div>
        {/each}
      </div>
    </div>
  </section>
  <section class="lookup panel">
    <a class="heading" href="#/math">
      <h2>素数判定</h2>
      <ArrowRight size={20} />
    </a>
    <form class="row" on:submit|preventDefault={lookup}>
      <input
        aria-label="数字または札"
        placeholder="数字または札（例：QK）"
        bind:value={input}
        maxlength="120"
        autocapitalize="characters"
        spellcheck="false"
      />
      <button class="primary" type="submit"><Search size={16} />判定</button>
    </form>
    <div class="links">
      <a href="#/math/live">対局支援</a>
    </div>
  </section>
  <div class="left">
    <section class="stack">
      <div class="spread">
        <div class="row">
          <h2>対局ロビー</h2>
          {#if loaded}<span class="tag num">{rooms.length}室</span>{/if}
        </div>
        <a class="more" href="#/play">ロビーを開く<ArrowRight size={16} /></a>
      </div>
      {#if rooms.length}
        <div>
          {#each rooms.slice(0, $prefs.homeRooms) as room (room.id)}
            {@const entry = roomEntry(room)}
            <div class="room">
              <div>
                <strong>{roomName(room)}</strong>
                <small class="muted">
                  {room.label}{room.official ? '' : '（改変）'} ・ {clockLabel(
                    room.clock,
                    ratedBotGame(room),
                  )}{room.ranked ? ' ・ レート戦' : ''}
                </small>
                {#if entry.reason}<small class="muted">{entry.reason}</small>{/if}
                {#if room.openHands}<span class="tag">{openHandsLabel}</span>
                {:else if room.spectatorHands}<span class="tag">観戦者に手札を公開</span>{/if}
              </div>
              <div class="status">
                <b class:accent={room.phase === 'waiting'} class:status-dot={room.myTurn}>
                  {room.myTurn
                    ? 'あなたの手番'
                    : room.phase === 'playing'
                      ? '対局中'
                      : room.invited
                        ? '招待'
                        : '待合室'}
                </b>
                <small class="num">{room.seats}{room.capacity ? '/' + room.capacity : ''}人</small>
              </div>
              <button disabled={busy || !$online} on:click={() => run(() => enterRoom(room))}>
                {entry.label}
              </button>
            </div>
          {/each}
          {#if rooms.length > $prefs.homeRooms}<a href="#/play">
              ほか{rooms.length - $prefs.homeRooms}室を見る
            </a>{/if}
        </div>
      {:else}
        <div class="vacant">
          {#if !loaded}<span class="muted">ロビーに接続しています。</span>
          {:else}
            <p>現在、公開中の部屋はありません。</p>
          {/if}
        </div>
      {/if}
    </section>
    <section class="robot panel spread">
      <div>
        <h2>botと対局</h2>
        <small class="muted">
          {$prefs.botPreset === 'standard'
            ? '標準ルール'
            : presets[$prefs.botPreset]}・{$prefs.botSeats}人・{soloLabel($me.guest, opponent)}
        </small>
      </div>
      <div class="row">
        <BotSelect target={$prefs.botPreset} bind:value={opponent} disabled={busy} />
        <button disabled={!$online || busy} on:click={bot}>対局開始</button>
      </div>
    </section>
    <nav
      class="shortcuts"
      class:custom={$prefs.homeLinks !== linkDefaults}
      style:--columns={Math.min(links.length, 3) || 1}
      aria-label="よく使う機能"
    >
      {#each links as link}
        {#if link.path === 'feedback'}
          <button class="bare" aria-haspopup="dialog" on:click={() => feedbackOpen.set(true)}>
            {link.name}<ChevronRight size={16} />
          </button>
        {:else}
          <a href={'#/' + link.path}>{link.name}<ChevronRight size={16} /></a>
        {/if}
      {/each}
      <div><a class="edit" href="#/settings/home">ホームを編集</a></div>
    </nav>
  </div>
  {#if features.learn || features.stats}<aside>
      {#if features.learn}<section>
          <a class="heading" href="#/learn">
            <h2>今日の学習</h2>
            <ArrowRight size={20} />
          </a>
          <a class="line" href={'#/learn/puzzles' + (daily ? '/' + daily : '')}>
            <span>
              詰め素数大富豪{#if puzzle}<small class="muted">
                  {puzzle.title}{puzzle.solved ? ' ・ 解答済み' : ''}
                </small>{/if}
            </span><ChevronRight size={16} />
          </a>
          <a class="line" href="#/learn/daily">
            <span>
              デイリーチャレンジ<small class="muted">全員同じ手札でタイムを競う</small>
            </span><ChevronRight size={16} />
          </a>
        </section>{/if}
      {#if features.stats}<section class="book">
          <a class="heading" href="#/stats">
            <h2>素数図鑑</h2>
            <ArrowRight size={20} />
          </a>
          <div class="spread">
            <div>
              {#if $me.guest}
                <p>対局で出会った素数を記録します。</p>
                <a class="more" href="#/user/register">登録して集める<ChevronRight size={16} /></a>
              {:else}
                <p>実戦で出した素数</p>
                <strong class="num">{collected}</strong> 種類
              {/if}
            </div>
            <a class="stars" href="#/stats/sky" aria-label="夜空ビューを開く">
              <svg width="96" height="96" viewBox="0 0 96 96">
                {#each Array.from({ length: 121 }, (_, i) => i) as i}
                  {@const n = stars.get(i)}
                  {@const star = n !== undefined && illuminated.has(n)}
                  <circle
                    cx={8 + (i % 11) * 8}
                    cy={8 + Math.floor(i / 11) * 8}
                    r={star ? 3.5 : n ? 2 : 1}
                    class:prime={n !== undefined}
                    data-prime={n}
                    class:star
                  />
                {/each}
              </svg>
            </a>
          </div>
        </section>{/if}
    </aside>{/if}
</div>

<style>
  .home {
    display: grid;
    grid-template-columns: minmax(0, 1.8fr) minmax(296px, 1fr);
    gap: 32px;
  }
  .left:last-child {
    grid-column: 1 / -1;
  }
  .hero {
    container-type: inline-size;
    border-radius: var(--large-radius);
    background: var(--accent-fill);
    color: var(--on-accent);
    position: relative;
    overflow: hidden;
    isolation: isolate;
    display: flex;
    align-items: center;
    min-height: 232px;
  }
  .headline {
    padding: 32px;
    position: relative;
    z-index: 1;
  }
  h1 {
    font-size: var(--xxl);
    letter-spacing: 0.08em;
    margin-bottom: 24px;
  }
  .headline .create {
    background: var(--on-accent);
    color: var(--accent-fill);
    border: 0;
    font-size: var(--md);
  }
  .headline .how {
    border: 2px solid color-mix(in srgb, currentColor 60%, transparent);
    color: inherit;
    background: transparent;
  }
  .headline .how:hover {
    color: inherit;
    border-color: currentColor;
  }
  .headline :focus-visible {
    outline-color: currentColor;
  }
  .art {
    position: absolute;
    width: clamp(96px, calc(100% - 300px), 54%);
    right: 0;
    top: 0;
    bottom: 0;
    z-index: -1;
    pointer-events: none;
  }
  .art svg {
    position: absolute;
    top: 0;
    left: 50%;
    transform: translateX(-50%);
    stroke: currentColor;
    stroke-width: 2;
    fill: none;
    opacity: 0.18;
  }
  .fan {
    position: absolute;
    width: 100px;
    height: 140px;
    top: calc(50% - 84px);
    left: calc(50% - 52px);
  }
  .fan div {
    position: absolute;
    transform: rotate(var(--a));
    transform-origin: 50% 208%;
  }
  .fan :global(.card) {
    border-color: #cdd9d0;
  }
  .heading,
  .line,
  .shortcuts :is(a, button),
  .more {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
    color: var(--text);
    text-decoration: none;
    font-weight: 700;
  }
  .heading :global(svg),
  .more,
  .links a {
    color: var(--accent);
  }
  .heading:hover,
  .line:hover,
  .shortcuts :is(a, button):hover,
  .more:hover {
    color: var(--accent);
    text-decoration: underline;
  }
  .lookup {
    display: flex;
    flex-direction: column;
    gap: 24px;
    justify-content: center;
  }
  .lookup form {
    flex-wrap: nowrap;
  }
  .lookup input {
    flex: 1;
  }
  .lookup button {
    flex: none;
  }
  .links {
    display: flex;
    gap: 8px 24px;
    flex-wrap: wrap;
  }
  .links a,
  .more {
    font-size: var(--sm);
    font-weight: 700;
    text-decoration: none;
  }
  .links a:hover {
    text-decoration: underline;
  }
  .left,
  aside {
    display: flex;
    flex-direction: column;
    gap: 24px;
    min-width: 0;
  }
  .room {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto auto;
    gap: 16px;
    align-items: center;
    padding: 16px 0;
    border-bottom: 2px solid var(--line);
  }
  .room:first-child {
    padding-top: 4px;
  }
  .room small {
    display: block;
  }
  .room button {
    color: var(--accent);
    border-color: var(--accent);
  }
  .status {
    text-align: right;
    font-size: var(--sm);
  }
  .vacant {
    padding: 32px 8px;
    text-align: center;
    border-block: 2px solid var(--line);
  }
  .robot h2 {
    font-size: var(--md);
  }
  .robot .row {
    min-width: 0;
    max-width: 100%;
  }
  .robot button {
    border-color: var(--accent);
    color: var(--accent);
  }
  .shortcuts {
    display: grid;
    grid-template-columns: repeat(var(--columns), minmax(0, 1fr));
    row-gap: 8px;
  }
  .shortcuts :is(a, button) {
    padding: 8px 16px;
    border-left: 2px solid var(--line);
    font-size: var(--sm);
  }
  .shortcuts button {
    line-height: inherit;
    text-align: left;
    border-radius: 0;
  }
  .shortcuts :is(a, button):nth-child(3n + 1) {
    padding-left: 0;
    border: none;
  }
  .shortcuts :is(a, button):last-child {
    padding-right: 0;
  }
  .shortcuts div {
    grid-column: 1/-1;
    display: flex;
    justify-content: end;
  }
  .shortcuts a.edit {
    font-size: var(--sm);
    color: var(--muted);
    font-weight: 400;
    border: none;
    padding-right: 0;
  }
  .line {
    padding: 16px 0;
    border-bottom: 2px solid var(--line);
    font-size: var(--sm);
  }
  .line small {
    display: block;
    font-weight: 400;
    margin-top: 4px;
  }
  .line :global(svg),
  .shortcuts :global(svg) {
    color: var(--muted);
  }
  .book {
    padding-top: 8px;
  }
  .book .spread {
    margin-top: 12px;
    flex-wrap: nowrap;
    gap: 8px;
  }
  .book p {
    font-size: var(--sm);
    margin-bottom: 8px;
  }
  .book strong {
    font-size: var(--xxl);
    color: var(--accent);
  }
  .book .more {
    justify-content: flex-start;
  }
  .stars {
    flex: none;
  }
  .stars circle {
    fill: var(--line);
  }
  .stars .prime {
    fill: var(--muted);
  }
  .stars .star {
    fill: var(--accent);
  }
  @media (min-width: 768px) {
    .fan {
      transform: scale(clamp(0.25, calc((100cqw - 300px) / 380px), 1));
    }
    .art svg {
      width: max(400px, 110%);
      height: 100%;
    }
  }
  @media (max-width: 767px) {
    .home {
      display: flex;
      flex-direction: column;
      gap: 24px;
    }
    .hero {
      min-height: 184px;
    }
    .headline {
      padding: 24px 16px;
    }
    .headline h1 {
      font-size: var(--xl);
      margin-bottom: 16px;
    }
    .headline .create {
      font-size: var(--sm);
      padding: 8px;
    }
    .headline .how {
      font-size: var(--sm);
      padding: 8px;
    }
    .art {
      width: 40%;
    }
    .art svg {
      left: 80%;
      top: 0;
      width: 240px;
      height: 180px;
    }
    .fan {
      left: calc(50% - 48px);
      top: calc(50% - 96px);
      transform: scale(clamp(0.32, calc((100cqw - 188px) / 400px), 0.65));
    }
    .left {
      display: contents;
    }
    .left section.stack {
      order: 1;
    }
    .lookup {
      order: 2;
      gap: 16px;
    }
    .robot {
      order: 3;
    }
    aside {
      order: 4;
    }
    .shortcuts {
      order: 5;
    }
    .shortcuts.custom {
      order: 3;
    }
    .shortcuts :is(a, button) {
      padding-inline: 8px;
      gap: 4px;
    }
    .room {
      gap: 8px;
    }
    .room small {
      font-size: var(--xs);
    }
    .robot .row {
      flex: 1 1 220px;
      justify-content: flex-end;
    }
    .robot .row :global(select),
    .robot button {
      flex-grow: 1;
    }
    .headline .row {
      width: min(100%, 200px);
    }
  }
</style>
