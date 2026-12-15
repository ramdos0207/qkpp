<script lang="ts">
  import { ArrowUp, ArrowDown, Settings, X } from 'lucide-svelte'
  import { call, me, toast } from '../app'
  import {
    levels,
    accessLabels,
    clockLabel,
    type Config,
    type Room,
    type Send,
    type Template,
  } from './api'
  import Chat from './Chat.svelte'
  import Avatar from '../Avatar.svelte'
  import Configure from './Configure.svelte'
  import Share from './Share.svelte'

  export let room: Room
  export let spectator = false
  export let send: Send
  export let busy: boolean
  let configuring = false
  let level = 2
  let title = ''
  let templates: Template[] = []
  let chosen = ''
  let templatePanel = false
  $: alone = room.players.every((p) => p.level || p.uid === room.host)
  $: if (owner && alone && templatePanel) void fetchTemplates()
  async function fetchTemplates() {
    try {
      templates = await call<Template[]>('play.templates')
    } catch (e) {
      toast((e as Error).message, true)
    }
  }
  async function apply() {
    if (!chosen || !confirm('現在のルール・bot・招待リンクを置き換えますか？')) return
    if (await send('applyTemplate', { template: chosen })) {
      chosen = ''
      toast('テンプレートを適用しました。')
    }
  }
  let friend = ''
  let guestName = $me.name
  let renaming = false
  $: host = room.players.find((p) => p.uid === room.host)!
  $: mine = room.me === null ? null : room.players[room.me]
  $: owner = mine?.uid === room.host && !room.tournament
  $: cfg = room.config
  $: full = cfg.capacity > 0 && room.players.length >= cfg.capacity
  $: ready = room.players.every((p) => p.ready) && room.players.length >= 2
  $: choices = $me.friends.filter((f) => !room.players.some((p) => p.uid === f.id))
  $: path = '/room/' + room.id + (cfg.access === 'private' ? '/' + room.key : '')
  $: settings = cfg.settings
  async function save(config: Config) {
    await call('play.config', { id: room.id, config })
    toast('部屋の設定を保存しました。')
  }
  async function saveTemplate() {
    if (await send('saveTemplate', { name: title })) {
      title = ''
      chosen = ''
      await fetchTemplates()
      toast('ロビーから同じ設定で部屋を作れます。')
    }
  }
  async function rename() {
    if (!$me.guest) return
    try {
      await call('guest.name', { name: guestName })
      renaming = false
    } catch (e) {
      toast((e as Error).message, true)
    }
  }
  async function join() {
    if ($me.guest && guestName !== $me.name) {
      try {
        await call('guest.name', { name: guestName })
      } catch (e) {
        toast((e as Error).message, true)
        return
      }
    }
    await send('join')
  }
</script>

<div class="page">
  <div class="spread">
    <div>
      <div class="row">
        <small class="accent"><b>待合室</b></small><span class="tag">
          {accessLabels[cfg.access]}
        </span>{#if room.round > 1}<span class="tag">第{room.round}局</span>{/if}
      </div>
      <h1>{cfg.title || host.name + 'の部屋'}</h1>
    </div>
    {#if mine && !room.tournament}<Share {path} share label="招待リンクをコピー" />{/if}
  </div>
  {#if settings.openHands}
    <p class="warning" role="status">
      <b>オープン戦</b>　対局中は全員の手札が対局者と観戦者に公開されます。
    </p>
  {/if}
  {#if !mine && spectator}
    <p class="muted">対局が始まると自動的に観戦に切り替わります。</p>
  {:else if !mine}
    <form class="panel spread" on:submit|preventDefault={join}>
      {#if full}
        <p>現在は満席です。開始後にこの画面で観戦できます。</p>
      {:else if cfg.ranked && $me.guest}
        <p>レート戦に参加するには<a href="#/user">ログインまたは登録</a>してください。</p>
      {:else}
        {#if $me.guest}<label class="field">
            ゲスト名<input bind:value={guestName} maxlength="24" required />
          </label>
        {:else}<p>{$me.name}として参加します。</p>{/if}
        <button class="primary" disabled={busy}>参加する</button>
      {/if}
    </form>
  {/if}
  <div class="layout">
    <section class="stack">
      <div class="spread">
        <h2>
          参加者　<span class="num">
            {room.players.length}{cfg.capacity ? ' / ' + cfg.capacity : ''}人
          </span>
        </h2>
        {#if owner && !full}
          <div class="row">
            <select class="level" aria-label="botの強さ" bind:value={level}>
              {#each levels.slice(1) as text, i}<option value={i + 1}>{text}</option>{/each}
            </select>
            <button disabled={busy} on:click={() => send('bot', { level })}>botを追加</button>
          </div>
        {/if}
      </div>
      <ol>
        {#each room.players as p, i (p.uid)}
          <li>
            <span class="muted num">{i + 1}</span>
            <div class="row">
              {#if !p.level && !p.guest}<Avatar user={p} size={32} />{/if}
              <b>{p.name}</b>
              {#if p.uid === mine?.uid}<small>（自分）</small>{/if}
              {#if !room.tournament && p.uid === host.uid}<span class="tag">ホスト</span>{/if}
              {#if p.guest && p.name !== 'ゲスト'}<span class="tag">ゲスト</span>{/if}
              {#if p.uid === mine?.uid && p.guest}<button
                  class="link"
                  on:click={() => {
                    guestName = $me.name
                    renaming = !renaming
                  }}
                >
                  名前を変更
                </button>{/if}
              {#if cfg.first === i && settings.preset !== 'classic'}<span class="tag">
                  先手
                </span>{/if}
            </div>
            <small class:accent={p.ready} class:muted={!p.ready}>
              {p.ready ? '準備完了' : '準備中'}
            </small>
            {#if owner && room.players.length > 1}
              <div class="buttons">
                <button
                  aria-label={p.name + 'を上へ'}
                  title="上へ"
                  disabled={busy || !i}
                  on:click={() => send('seat', { from: i, to: i - 1 })}
                >
                  <ArrowUp size={16} />
                </button>
                <button
                  aria-label={p.name + 'を下へ'}
                  title="下へ"
                  disabled={busy || i + 1 === room.players.length}
                  on:click={() => send('seat', { from: i, to: i + 1 })}
                >
                  <ArrowDown size={16} />
                </button>
                <button
                  aria-label={p.name + 'を外す'}
                  title="外す"
                  disabled={busy || p.uid === mine?.uid}
                  on:click={() => {
                    if (
                      p.level ||
                      confirm(
                        p.name +
                          'さんを部屋から外しますか？' +
                          (cfg.access === 'private' ? '招待リンクも更新されます。' : ''),
                      )
                    )
                      void send('remove', { seat: i })
                  }}
                >
                  <X size={16} />
                </button>
              </div>
            {/if}
          </li>
        {/each}
      </ol>
      {#if renaming}
        <form class="row invite" on:submit|preventDefault={rename}>
          <input aria-label="新しいゲスト名" bind:value={guestName} maxlength="24" required />
          <button disabled={busy}>保存</button>
          <button type="button" on:click={() => (renaming = false)}>取消</button>
        </form>
      {/if}
      {#if mine}
        <div class="spread">
          {#if owner}
            <small class="muted">
              {room.players.length === 1
                ? '対局相手を招待するか、botを追加してください。'
                : ready
                  ? '全員の準備が整いました。'
                  : 'ほかの人の準備を待っています。'}
            </small>
            <button class="primary start" disabled={busy || !ready} on:click={() => send('start')}>
              対局開始
            </button>
          {:else}
            <small class="muted">
              {room.tournament
                ? '全員が準備完了すると自動で開始します。'
                : '設定を確認したら準備完了を押してください。'}
            </small>
            <button
              class:primary={!mine.ready}
              disabled={busy}
              on:click={() => send('ready', { ready: !mine?.ready })}
            >
              {mine.ready ? '準備を取り消す' : '準備完了'}
            </button>
          {/if}
        </div>
      {/if}
      {#if owner && choices.length && !full}
        <div class="row invite">
          <select bind:value={friend} aria-label="招待先">
            <option value="">フレンドを選択</option>
            {#each choices as f}<option value={f.id}>{f.name}</option>{/each}
          </select>
          <button
            disabled={!friend || busy}
            on:click={async () => {
              if (await send('invite', { uid: friend })) {
                friend = ''
                toast('招待を送りました。')
              }
            }}
          >
            招待
          </button>
        </div>
      {/if}
    </section>

    <section class="stack details">
      <div class="panel stack">
        <div class="spread">
          <h2>部屋の設定</h2>
          {#if owner}<button on:click={() => (configuring = true)}>
              <Settings size={16} />設定を変更
            </button>{/if}
        </div>
        <div>
          <strong>{room.label}</strong>
          {#if !room.official}<small class="warning">改変あり</small>{/if}
        </div>
        <dl>
          <dt>時計</dt>
          <dd>{clockLabel(cfg.clock)}</dd>
          <dt>レート</dt>
          <dd>{cfg.ranked ? 'あり' : 'なし'}</dd>
          <dt>先手</dt>
          <dd>
            {settings.preset === 'classic'
              ? 'ダイヤの3'
              : cfg.first === null
                ? 'ランダム'
                : room.players[cfg.first]?.name}
          </dd>
          {#if settings.preset !== 'classic'}
            <dt>配札</dt>
            <dd>{settings.handSize}枚</dd>
            <dt>ペナルティ</dt>
            <dd>{settings.penalty < 0 ? '出した枚数' : settings.penalty + '枚'}</dd>
          {/if}
        </dl>
        <details>
          <summary>ルールの詳細</summary>
          <dl>
            {#if settings.preset === 'classic'}
              <dt>特殊役</dt>
              <dd>8切り・3スペ返し・階段革命</dd>
            {:else}
              <dt>進数</dt>
              <dd>{settings.base}進数</dd>
              <dt>出せる数</dt>
              <dd>
                {settings.allow
                  .map((x) => ({ prime: '素数', composite: '合成数', semiprime: '半素数' })[x])
                  .join('・')}
              </dd>
              <dt>合成数出し</dt>
              <dd>{settings.factors ? 'あり' : 'なし'}</dd>
              <dt>57切り</dt>
              <dd>{settings.cut57 ? 'あり' : 'なし'}</dd>
              <dt>1729革命</dt>
              <dd>{settings.revolution1729 ? 'あり' : 'なし'}</dd>
              <dt>パス後</dt>
              <dd>{settings.lockPass ? '場流しまで待機' : '再び出せる'}</dd>
              <dt>山札補充</dt>
              <dd>
                {settings.refill === 'fifo'
                  ? '古い順'
                  : settings.refill === 'shuffle'
                    ? 'シャッフル'
                    : 'なし'}
              </dd>
            {/if}
            <dt>デッキ数</dt>
            <dd>{settings.decks || '自動'}</dd>
            <dt>札</dt>
            <dd class="number">{settings.deck}</dd>
            <dt>ジョーカー</dt>
            <dd>{settings.jokers}枚</dd>
            <dt>終局</dt>
            <dd>{settings.firstWin ? '最初の1人が上がる' : '全員の順位が決まる'}</dd>
          </dl>
          {#each settings.modules as mod}
            <h3>{mod.name}</h3>
            <small class="muted number">{mod.hash}</small>
            {#each mod.params as param}<p>
                {param.description}　{settings.params[param.key] ?? param.default}
              </p>{/each}
          {/each}
        </details>
        {#if mine}
          <details bind:open={templatePanel}>
            <summary>部屋テンプレート</summary>
            {#if owner && alone && templates.length}
              <form class="row invite" on:submit|preventDefault={apply}>
                <select bind:value={chosen} aria-label="保存したテンプレート">
                  <option value="" disabled>保存した設定を選択</option>
                  {#each templates as t}<option value={t.id}>{t.name}</option>{/each}
                </select>
                <button disabled={busy || !chosen}>適用</button>
              </form>
            {/if}
            <form class="row invite" on:submit|preventDefault={saveTemplate}>
              <input
                aria-label="テンプレート名"
                placeholder="テンプレート名"
                bind:value={title}
                maxlength="32"
                required
              />
              <button disabled={busy || !title.trim()}>保存</button>
            </form>
            <small class="muted">同じ名前で保存すると上書きします。</small>
          </details>
        {/if}
      </div>
    </section>
    {#if room.chat}
      <div class="stack"><Chat {room} {send} {busy} messages={room.chat} /></div>
    {/if}
  </div>
  <div class="spread">
    <a href="#/play">ロビーに戻る</a>
    {#if mine && !room.tournament}<button on:click={() => send('leave')} disabled={busy}>
        退室
      </button>{/if}
  </div>
</div>
{#if configuring && owner}
  <Configure {room} {save} close={() => (configuring = false)} />
{/if}

<style>
  .layout {
    display: grid;
    grid-template-columns: minmax(0, 3fr) minmax(320px, 2fr);
    gap: 24px 32px;
    align-items: start;
  }
  .details {
    grid-area: 1/2/3/3;
  }
  .level {
    width: auto;
  }
  ol {
    list-style: none;
    padding: 0;
  }
  li {
    display: grid;
    grid-template-columns: 24px minmax(0, 1fr) auto auto;
    align-items: center;
    gap: 8px;
    padding-block: 12px;
    border-bottom: 2px solid var(--line);
  }
  .buttons {
    display: flex;
    gap: 4px;
  }
  .buttons button {
    width: 36px;
    min-height: 36px;
    padding: 4px;
  }
  .start {
    min-width: 120px;
  }
  dl {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    font-size: var(--sm);
    gap: 8px 16px;
  }
  dt {
    color: var(--muted);
  }
  dd {
    font-weight: 700;
  }
  details {
    font-size: var(--sm);
  }
  details > dl,
  details > form {
    margin-block: 12px;
  }
  .invite {
    flex-wrap: nowrap;
  }
  .invite button {
    flex: none;
  }
  @media (max-width: 767px) {
    .layout {
      display: flex;
      flex-direction: column;
      gap: 24px;
      align-items: stretch;
    }
    li {
      grid-template-columns: 16px minmax(0, 1fr) auto;
    }
    .buttons {
      grid-column: 2/-1;
      justify-content: flex-end;
    }
  }
</style>
