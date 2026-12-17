<script lang="ts">
  import { ArrowUp, ArrowDown, Settings, X } from 'lucide-svelte'
  import { call, me, toast } from '../app'
  import {
    levels,
    accessLabels,
    clockLabel,
    previousResult,
    type Config,
    type Room,
    type Send,
    type Template,
  } from './api'
  import BotEditor from './BotEditor.svelte'
  import Chat from './Chat.svelte'
  import Avatar from '../Avatar.svelte'
  import Configure from './Configure.svelte'
  import Share from './Share.svelte'
  import SaveTemplate from './SaveTemplate.svelte'
  import StreamLinks from './StreamLinks.svelte'
  import RuleDetails from './RuleDetails.svelte'
  import RuleLink from './RuleLink.svelte'
  import SetupChanges from './SetupChanges.svelte'
  import SwapSeats from './SwapSeats.svelte'
  import FirstSeat from './FirstSeat.svelte'
  import { openRuleEditor } from '../rules/launch'
  import { hasRule, presetLabel } from '../rules/types'
  import { closing, exchangeLabel, openHandsNotice, seating, usesDeck } from './setup'
  import { penaltyText } from './mode'
  import { clearPlay, receivedPlay } from './launch'

  export let room: Room
  export let spectator = false
  export let secret = ''
  export let send: Send
  export let reload: () => Promise<void>
  export let busy: boolean
  let incoming = receivedPlay(room.id)?.settings
  let configuring = !!incoming
  const kinds = {
    general: '汎用',
    family: '素数大富豪系',
    prime: '素数大富豪',
    custom: '自作',
    http: '外部HTTP',
  }
  let kind = 'auto',
    wasm = '',
    token = '',
    connecting = false
  $: if (kind !== 'custom') wasm = ''
  $: if (kind === 'http') count = 1
  let level = 2
  let count = 1
  let editSeat = -1
  let editRevision = -1
  let strength = 1
  $: if (editRevision !== room.setupRevision) editSeat = -1
  function chooseBot(i: number) {
    editRevision = room.setupRevision
    editSeat = editSeat === i ? -1 : i
    strength = room.players[i].level
  }
  async function changeBot() {
    if (busy || editSeat < 0 || editRevision !== room.setupRevision) return
    if (await send('bot', { seat: editSeat, level: strength, setupRevision: editRevision }))
      editSeat = -1
  }
  let templates: Template[] = []
  let chosen = ''
  let templatePanel = false
  $: alone = room.players.every((p) => p.level || p.uid === room.host)
  $: if (owner && templatePanel) void fetchTemplates()
  $: selected = templates.find((t) => t.id === chosen)
  async function fetchTemplates() {
    try {
      templates = await call<Template[]>('play.templates')
    } catch (e) {
      toast((e as Error).message, true)
    }
  }
  async function apply() {
    if (busy || !selected || !alone) return
    if (
      !chosen ||
      !confirm(
        '「' +
          selected.name +
          '」を適用して、' +
          accessLabels[selected.config.access] +
          'の部屋にしますか？現在の設定・bot・招待リンクは置き換わり、チャット履歴も消えます。',
      )
    )
      return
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
  $: full = room.players.length >= (cfg.capacity || 16)
  $: ready = room.players.every((p) => p.ready) && room.players.length >= 2
  $: choices = $me.friends.filter((f) => !room.players.some((p) => p.uid === f.id))
  $: key = cfg.access === 'private' ? room.key || secret : ''
  $: path = '/room/' + room.id + (key ? '/' + key : '')
  $: settings = cfg.settings
  $: canUsePrime = room.official && !['classic', 'semiprime'].includes(settings.preset)
  $: if (cfg.ranked || (kind === 'prime' && !canUsePrime)) kind = 'auto'
  $: if (!owner || !room.players.some((p) => p.botKind === 'http')) token = ''
  $: plan = seating(settings, room.players.length, room.previous, cfg.capacity)
  $: openSeats = Math.max(0, (cfg.capacity || 16) - room.players.length)
  $: batch = Math.min(15, openSeats, plan.team ? Math.max(0, 4 - room.players.length) : 15)
  $: if (count > Math.max(batch, 1) || !count) count = 1
  $: prior = new Map(room.previous.map((seat, i) => [seat, i + 1]))
  async function addBots() {
    if (busy || !batch || count > batch) return
    if (
      room.round > 1 &&
      !confirm('参加者を追加すると連戦が終了し、通算成績がリセットされます。続けますか？')
    )
      return
    if (kind === 'http') {
      connecting = true
      try {
        const result = await call<{ botToken: string }>('play.bot', {
          id: room.id,
          setupRevision: room.setupRevision,
          level,
          remote: true,
        })
        token = result.botToken
        await reload()
      } catch (e) {
        toast((e as Error).message, true)
      } finally {
        connecting = false
      }
      return
    }
    const policy = kind === 'custom' ? { custom: wasm } : kind
    if (await send('bot', { level, count, policy })) count = 1
  }
  function openRules(mode: 'edit' | 'trial') {
    if (busy) return
    if (
      mine?.ready &&
      !owner &&
      !confirm('準備が完了しています。離席中でも対局が始まります。ルール画面に移動しますか？')
    )
      return
    openRuleEditor(settings, mode, room.label, plan.seats)
  }
  async function save(config: Config, setupRevision: number) {
    if (busy) throw new Error('部屋の更新が終わってから、もう一度保存してください。')
    try {
      await call('play.config', {
        id: room.id,
        config,
        setupRevision,
        keepPreset: !!room.eventPreset,
      })
    } finally {
      await reload()
    }
  }
  async function rename() {
    if (busy || !$me.guest) return
    try {
      await call('guest.name', { name: guestName })
      renaming = false
    } catch (e) {
      toast((e as Error).message, true)
    }
  }
  async function join() {
    if (busy) return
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
        {#if room.previousId}
          <small>
            <a href={previousResult(room)} target="_blank" rel="noopener">
              第{room.round - 1}局の結果（別タブ）
            </a>
          </small>
        {/if}
      </div>
      <h1>{cfg.title || host.name + 'の部屋'}</h1>
      {#if !room.official && !room.eventPreset}<RuleLink {room} />{/if}
    </div>
    {#if mine && !room.tournament}<Share {path} share label="招待リンクをコピー" />{/if}
  </div>
  {#if room.eventPreset && mine}
    <label class="field">
      招待リンク<input
        readonly
        value={location.origin + location.pathname + '#' + path}
        on:focus={(e) => e.currentTarget.select()}
      />
    </label>
  {/if}
  {#if settings.openHands && !room.eventPreset}
    <p class="warning" role="status">
      <b> オープン戦 </b>　{openHandsNotice(settings)}
    </p>
  {/if}
  {#if !mine && (spectator || room.tournament || room.restriction || (cfg.ranked && $me.guest) || full)}
    <div class="panel stack">
      {#if spectator && room.players.some((p) => p.uid === $me.id)}
        <a href={'#/room/' + room.id}>自分の席に戻る</a>
      {:else if room.tournament}
        <p>大会の出場者が対局する卓です。</p>
      {:else if full}
        <p>現在は満席です。</p>
      {:else if cfg.ranked && $me.guest}
        <p>レート戦に参加するには<a href="#/user">ログインまたは登録</a>してください。</p>
      {:else if room.restriction === 'friends'}
        <p>通信対局にはホストのフレンドだけが参加できます。</p>
      {:else if spectator}
        <a href={'#' + path}>待合室を開く</a>
      {/if}
      <p class="muted">対局が始まると自動的に観戦に切り替わります。</p>
    </div>
  {:else if !mine}
    <form class="panel spread" on:submit|preventDefault={join}>
      {#if $me.guest}<label class="field">
          ゲスト名<input bind:value={guestName} maxlength="24" required />
        </label>
      {:else}<p>{$me.name}として参加します。</p>{/if}
      <button class="primary" disabled={busy}>参加する</button>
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
        {#if owner && batch}
          <div class="row">
            {#if !cfg.ranked}
              <select
                class="level"
                aria-label="botの種類"
                bind:value={kind}
                disabled={busy || connecting}
              >
                <option value="auto">自動選択</option>
                {#each Object.entries(kinds) as [id, label]}
                  <option value={id} disabled={id === 'prime' && !canUsePrime}>
                    {label}
                  </option>
                {/each}
              </select>
            {/if}
            <select class="level" aria-label="botの強さ" bind:value={level}>
              {#each levels.slice(1) as text, i}<option value={i + 1}>{text}</option>{/each}
            </select>
            {#if batch > 1 && kind !== 'http'}
              <select class="level" aria-label="追加するbotの人数" bind:value={count}>
                {#each Array(batch) as _, i}<option value={i + 1}>{i + 1}人</option>{/each}
              </select>
            {/if}
            <button
              disabled={busy || connecting || (kind === 'custom' && !wasm)}
              on:click={addBots}
            >
              botを追加
            </button>
          </div>
        {/if}
      </div>
      {#if owner && kind === 'custom' && !cfg.ranked}<BotEditor bind:wasm />{/if}
      {#if owner && kind === 'http' && !cfg.ranked}
        <small>
          追加後に表示される接続鍵で /api/bot
          に接続します。手番は最長30秒です。再戦やテンプレートでは自動選択に戻ります。
        </small>
      {/if}
      {#if owner && token}
        <div class="panel stack">
          <label class="field">外部botの接続鍵<input readonly value={token} /></label>
          <small>
            部屋IDは {room.id} です。鍵はこの画面でのみ確認できます。ほかの人に渡さないでください。
          </small>
          <button on:click={() => (token = '')}>鍵を隠す</button>
        </div>
      {/if}
      {#if owner && room.players.length > 1}
        {#key room.setupRevision}<FirstSeat {room} {busy} {send} />{/key}
      {/if}
      {#if owner && room.players.length > 2}
        <SwapSeats {room} {busy} {send} team={plan.team} />
      {/if}
      <ol>
        {#each room.players as p, i (p.uid)}
          <li>
            <span class="muted num">{i + 1}</span>
            <div class="row">
              {#if !p.level && !p.guest}<Avatar user={p} size={32} />{/if}
              <b>{p.name}</b>
              {#if p.botKind}<small>
                  {kinds[p.botKind]}{p.botRating ? '・レート ' + p.botRating : ''}
                </small>{/if}
              {#if p.level && cfg.ranked}<span class="tag">bot</span>{/if}
              {#if owner && p.level && !cfg.ranked}
                <button
                  class="link"
                  aria-expanded={editSeat === i}
                  aria-label={p.name + 'の強さを変更'}
                  disabled={busy}
                  on:click={() => chooseBot(i)}
                >
                  強さを変更
                </button>
              {/if}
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
              {#if cfg.first === i && !hasRule(settings, 'diamondStart')}<span class="tag">
                  先手
                </span>{/if}
              {#if plan.team}<span class="tag">{i % 2 ? 'B組' : 'A組'}</span>{/if}
              {#if plan.extra.get(i)}<small>配札＋{plan.extra.get(i)}枚</small>{/if}
              {#if plan.noX.has(i)}<small>Xなし</small>{/if}
              {#if room.round > 1}
                {#if prior.has(i) && !plan.team}<small class="muted num">
                    前局{prior.get(i)}位
                  </small>{/if}
                <small class="muted num">通算{p.wins}勝</small>
              {/if}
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
                      (p.level && room.round === 1) ||
                      confirm(
                        p.name +
                          'さんを部屋から外しますか？' +
                          (cfg.access === 'private' && !p.level
                            ? '招待リンクも更新されます。'
                            : '') +
                          (room.round > 1 ? '連戦が終了し、通算成績がリセットされます。' : ''),
                      )
                    )
                      void send('remove', { seat: i })
                  }}
                >
                  <X size={16} />
                </button>
              </div>
            {/if}
            {#if owner && !cfg.ranked && p.level && editSeat === i}
              <form class="strength" on:submit|preventDefault={changeBot}>
                <div class="row">
                  <select aria-label={p.name + 'の次の強さ'} class="level" bind:value={strength}>
                    {#each levels.slice(1) as text, j}<option value={j + 1}>{text}</option>{/each}
                  </select>
                  <button disabled={busy || strength === p.level}>変更する</button>
                  <button type="button" disabled={busy} on:click={() => (editSeat = -1)}>
                    取消
                  </button>
                </div>
                <small class="muted">
                  {room.round > 1
                    ? '席順は変わりません。連戦は終了し、通算勝数はリセットされます。'
                    : '席順は変わりません。'}
                  {#if !alone}ほかの参加者の準備を解除します。{/if}
                </small>
              </form>
            {/if}
          </li>
        {/each}
      </ol>
      {#if plan.warning && !room.eventPreset}
        <p class="warning" role="status">{plan.warning}</p>
      {/if}
      {#if mine && !owner && !room.tournament}
        <SetupChanges {room} />
      {/if}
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
              {room.eventPreset ? '対局を始める' : '対局開始'}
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
          {#if owner}<button disabled={busy} on:click={() => (configuring = true)}>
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
            {#if hasRule(settings, 'diamondStart')}ダイヤの3<br /><small>
                なければ{cfg.first === null ? 'ランダム' : room.players[cfg.first]?.name}
              </small>
            {:else}{cfg.first === null ? 'ランダム' : room.players[cfg.first]?.name}{/if}
          </dd>
          {#if room.eventPreset}
            <dt>操作</dt>
            <dd>
              {room.eventPreset.actions
                .map((a) => (typeof a.label === 'string' ? a.label : a.id))
                .join('・')}
            </dd>
          {:else}
            <dt>配札</dt>
            {#if hasRule(settings, 'dealAll')}
              <dd>全札配り</dd>
            {:else}
              <dd>{settings.handSize}枚{plan.uncertain || plan.extra.size ? '（基本）' : ''}</dd>
            {/if}
            {#if hasRule(settings, 'penalty')}
              <dt>誤宣言</dt>
              <dd>{penaltyText(settings)}</dd>
            {/if}
            {#if hasRule(settings, 'exchange') && room.previous.length}
              <dt>札交換</dt>
              <dd>{exchangeLabel(settings)}</dd>
            {/if}
            {#if !plan.uncertain && room.players.length >= 2 && !plan.warning && (!room.official || room.round > 1)}
              <dt>使用する札</dt>
              <dd>{plan.perDeck}枚 × {plan.copies}組</dd>
              {#if !hasRule(settings, 'dealAll') && usesDeck(settings)}
                <dt>開始時の山札</dt>
                <dd>{plan.remaining}枚</dd>
              {/if}
            {/if}
          {/if}
        </dl>
        {#if !room.eventPreset}<RuleDetails {settings} />{/if}
        <div class="row rules">
          {#if owner && !room.players.some((p) => p.level)}<a href={'#/rules/table/' + room.id}>
              プリセットを選ぶ
            </a>{/if}
          {#if !room.eventPreset}<button disabled={busy} on:click={() => openRules('trial')}>
              試し対局
            </button>
            <button disabled={busy} on:click={() => openRules('edit')}>複製して編集</button>{/if}
        </div>
        {#if !room.official && !room.eventPreset}
          <small class="muted">
            ルール画面でコピーを開きます。待合室の設定や参加者は変わりません。
          </small>
        {/if}
        {#if mine || spectator}
          <StreamLinks id={room.id} access={cfg.access} accessKey={key} />
        {/if}
        {#if mine}
          <details bind:open={templatePanel}>
            <summary>部屋テンプレート</summary>
            {#if owner && templates.length}
              <div class="stack templates">
                <select bind:value={chosen} aria-label="保存したテンプレート">
                  <option value="" disabled>保存した設定を選択</option>
                  {#each templates as t}<option value={t.id}>{t.name}</option>{/each}
                </select>
                {#if selected}
                  <div>
                    <b>
                      {selected.eventBundle?.preset.name ?? presetLabel(selected.config.settings)}
                    </b>
                    <p class="muted">
                      {accessLabels[selected.config.access]} ・ {clockLabel(selected.config.clock)} ・
                      bot {selected.bots.length}人
                    </p>
                    {#if !selected.eventBundle}<RuleDetails
                        settings={selected.config.settings}
                      />{/if}
                  </div>
                  <div class="row">
                    {#if !selected.eventBundle && !room.eventPreset}<button
                        disabled={busy}
                        on:click={() => {
                          incoming = selected?.config.settings
                          configuring = true
                        }}
                      >
                        ルールだけ読み込む
                      </button>{/if}
                    {#if alone}<button disabled={busy} on:click={apply}>すべて適用</button>{/if}
                  </div>
                  <small class="muted">
                    ルールだけ読み込むと、参加者や公開範囲を保ったまま設定画面で確認できます。
                  </small>
                {/if}
              </div>
            {/if}
            <SaveTemplate
              {room}
              {send}
              {busy}
              afterSave={() => {
                chosen = ''
                if (owner) void fetchTemplates()
              }}
            />
          </details>
        {/if}
      </div>
    </section>
    {#if room.chat}
      {#key room.key}
        <div class="stack"><Chat {room} {send} {busy} messages={room.chat} /></div>
      {/key}
    {/if}
  </div>
  <div class="spread">
    <a href="#/play">ロビーに戻る</a>
    {#if mine && !room.tournament}<button
        on:click={() => send('leave', { expectedPhase: 'waiting' })}
        disabled={busy}
      >
        退室
      </button>{/if}
  </div>
</div>
{#if configuring && owner}
  <Configure
    {room}
    {save}
    {busy}
    {incoming}
    close={() => {
      configuring = false
      incoming = undefined
      clearPlay()
    }}
  />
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
  .rules button {
    flex: 1 0 auto;
    padding-inline: 8px;
  }
  .level {
    width: auto;
  }
  .strength {
    grid-column: 2 / -1;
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
  .templates {
    margin-block: 12px;
    gap: 8px;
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
