<script lang="ts">
  import { untrack } from 'svelte'
  import { ArrowUp, ArrowDown, Settings, X } from '@lucide/svelte'
  import { call, me, toast } from '../app'
  import {
    levels,
    accessLabels,
    clockLabel,
    previousResult,
    ratedBotGame,
    ratedBotNotice,
    type Room,
    type Send,
  } from './api'
  import BotSelect from './BotSelect.svelte'
  import { botRequest } from './bots'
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
  import { featureDescriptions, hasRule, openHandsLabel } from '../rules/types'
  import { closing, exchangeLabel, openHandsNotice, seating, usesDeck } from './setup'
  import { penaltyText } from './mode'
  import { clearPlay, receivedPlay } from './launch'

  interface Props {
    room: Room
    spectator?: boolean
    secret?: string
    send: Send
    reload: () => Promise<void>
    busy: boolean
  }

  let { room, spectator = false, secret = '', send, reload, busy }: Props = $props()
  let incoming = $state(untrack(() => receivedPlay(room.id)?.settings))
  let configuring = $state(untrack(() => !!incoming))
  const kinds = { auto: '自動選択', custom: '自作', official: '公式bot', published: '公開bot' }
  let kind = $state(untrack(() => (room.custom ? 'auto' : 'easy')))
  let buildId = $state('')
  let level = $state(2)
  let refresh = $state(0)
  $effect(() => {
    if (kind !== 'custom') buildId = ''
  })
  let count = $state(1)
  let editSeat = $state(-1)
  let editRevision = $state(-1)
  let strength = $state(1)
  let replacement = $state('')
  $effect(() => {
    if (editRevision !== room.setupRevision) editSeat = -1
  })
  function chooseBot(i: number) {
    editRevision = room.setupRevision
    editSeat = editSeat === i ? -1 : i
    strength = room.players[i].level
    replacement = room.players[i].botId ?? 'auto'
  }
  async function changeBot() {
    if (busy || editSeat < 0 || editRevision !== room.setupRevision) return
    const choice = room.players[editSeat].botId ? botRequest(replacement) : { level: strength }
    if (await send('bot', { seat: editSeat, ...choice, setupRevision: editRevision })) editSeat = -1
  }
  const alone = $derived(room.players.every((p) => p.level || p.uid === room.host))
  let friend = $state('')
  let guestName = $state($me.name)
  let renaming = $state(false)
  const host = $derived(room.players.find((p) => p.uid === room.host)!)
  const mine = $derived(room.me === null ? null : room.players[room.me])
  const owner = $derived(mine?.uid === room.host && !room.tournament)
  const cfg = $derived(room.config)
  const full = $derived(room.players.length >= (cfg.capacity || 16))
  const ready = $derived(room.players.every((p) => p.ready) && room.players.length >= 2)
  const choices = $derived($me.friends.filter((f) => !room.players.some((p) => p.uid === f.id)))
  const key = $derived(cfg.access === 'private' ? room.key || secret : '')
  const path = $derived('/room/' + room.id + (key ? '/' + key : ''))
  const settings = $derived(cfg.settings)
  const plan = $derived(seating(settings, room.players.length))
  const openSeats = $derived(Math.max(0, (cfg.capacity || 16) - room.players.length))
  const batch = $derived(Math.min(15, openSeats))
  $effect(() => {
    if (count > Math.max(batch, 1) || !count) count = 1
  })
  const prior = $derived(new Map(room.previous.map((seat, i) => [seat, i + 1])))
  async function addBots() {
    if (busy || !batch || count > batch) return
    if (
      room.round > 1 &&
      !confirm('参加者を追加すると連戦が終了し、通算成績がリセットされます。続けますか？')
    )
      return
    const choice = kind === 'custom' ? { policy: { buildId }, level } : botRequest(kind)
    if (await send('bot', { ...choice, count })) count = 1
  }
  function openRules(mode: 'edit' | 'trial') {
    if (busy) return
    if (
      mine?.ready &&
      !owner &&
      !confirm('準備が完了しています。離席中でも対局が始まります。ルール画面に移動しますか？')
    )
      return
    openRuleEditor($state.snapshot(settings), mode, room.label, plan.seats)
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
        <small class="accent"><b>待合室</b></small>
        {#if room.eventId}<a href={'#/events/' + room.eventId}>大会に戻る</a>{/if}<span class="tag">
          {accessLabels[cfg.access]}
        </span>{#if cfg.ranked}<span class="tag">レート戦</span>{/if}
        {#if room.round > 1}<span class="tag">第{room.round}局</span>{/if}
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
        onfocus={(e) => e.currentTarget.select()}
      />
    </label>
  {/if}
  {#if settings.openHands && !room.eventPreset}
    <p class="warning" role="status">
      <b>{openHandsLabel}</b>　{openHandsNotice(settings)}
    </p>
  {:else if cfg.spectatorHands}
    <p class="warning" role="status">
      <b>観戦者に手札を公開</b>　対局中は観戦・配信画面に全員の手札が表示されます。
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
    <form
      class="panel spread"
      onsubmit={(event) => {
        event.preventDefault()
        join()
      }}
    >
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
            <BotSelect
              bind:value={kind}
              target={room.botTarget ?? null}
              standard={!room.custom}
              showRating={room.official}
              ranked={cfg.ranked}
              edit
              disabled={busy}
              {refresh}
            />
            {#if batch > 1}
              <select class="level" aria-label="追加するbotの人数" bind:value={count}>
                {#each Array(batch) as _, i}<option value={i + 1}>{i + 1}人</option>{/each}
              </select>
            {/if}
            <button disabled={busy || (kind === 'custom' && !buildId)} onclick={addBots}>
              botを追加
            </button>
          </div>
        {/if}
      </div>
      {#if owner && kind === 'custom' && !cfg.ranked}
        {#await import('./BotEditor.svelte')}
          <p role="status">bot編集を読み込み中…</p>
        {:then editor}
          {#key room.botTarget}
            <editor.default
              bind:buildId
              bind:level
              preset={room.custom ? undefined : settings.preset}
              target={room.botTarget ?? null}
              label={room.label}
              changed={() => refresh++}
            />
          {/key}
        {:catch}
          <p class="error" role="alert">
            bot編集を読み込めませんでした。画面を更新してお試しください。
          </p>
        {/await}
      {/if}
      {#if owner && room.players.length > 1}
        {#key room.setupRevision}<FirstSeat {room} {busy} {send} />{/key}
      {/if}
      {#if owner && room.players.length > 2}
        <SwapSeats {room} {busy} {send} />
      {/if}
      <ol>
        {#each room.players as p, i (p.uid)}
          <li>
            <span class="muted num">{i + 1}</span>
            <div class="row">
              {#if !p.level && !p.guest}<Avatar user={p} size={32} />{/if}
              <b>{p.name}</b>
              {#if p.botKind}<small>
                  {kinds[p.botKind]}{p.botVersion ? ' v' + p.botVersion : ''}{p.botRating
                    ? '・レート ' + p.botRating
                    : ''}
                </small>{/if}
              {#if p.level && cfg.ranked}<span class="tag">bot</span>{/if}
              {#if owner && p.level && !cfg.ranked}
                <button
                  class="link"
                  aria-expanded={editSeat === i}
                  aria-label={p.name + (p.botId ? 'を交代' : 'の強さを変更')}
                  disabled={busy}
                  onclick={() => chooseBot(i)}
                >
                  {p.botId ? 'botを交代' : '強さを変更'}
                </button>
              {/if}
              {#if p.uid === mine?.uid}<small>（自分）</small>{/if}
              {#if !room.tournament && p.uid === host.uid}<span class="tag">ホスト</span>{/if}
              {#if p.guest && p.name !== 'ゲスト'}<span class="tag">ゲスト</span>{/if}
              {#if p.uid === mine?.uid && p.guest}<button
                  class="link"
                  onclick={() => {
                    guestName = $me.name
                    renaming = !renaming
                  }}
                >
                  名前を変更
                </button>{/if}
              {#if cfg.first === i && !hasRule(settings, 'diamondStart')}<span class="tag">
                  先手
                </span>{/if}
              {#if room.round > 1}
                {#if prior.has(i)}<small class="muted num">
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
                  onclick={() => send('seat', { from: i, to: i - 1 })}
                >
                  <ArrowUp size={16} />
                </button>
                <button
                  aria-label={p.name + 'を下へ'}
                  title="下へ"
                  disabled={busy || i + 1 === room.players.length}
                  onclick={() => send('seat', { from: i, to: i + 1 })}
                >
                  <ArrowDown size={16} />
                </button>
                <button
                  aria-label={p.name + 'を外す'}
                  title="外す"
                  disabled={busy || p.uid === mine?.uid}
                  onclick={() => {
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
              <form
                class="strength"
                onsubmit={(event) => {
                  event.preventDefault()
                  changeBot()
                }}
              >
                <div class="row">
                  {#if p.botId}
                    <BotSelect
                      label={p.name + 'の交代相手'}
                      bind:value={replacement}
                      target={room.botTarget ?? null}
                      standard={!room.custom}
                      showRating={room.official}
                      disabled={busy}
                    />
                  {:else}
                    <select aria-label={p.name + 'の次の強さ'} class="level" bind:value={strength}>
                      {#each levels.slice(1) as text, j}<option value={j + 1}>{text}</option>{/each}
                    </select>
                  {/if}
                  <button
                    disabled={busy || (p.botId ? replacement === p.botId : strength === p.level)}
                  >
                    変更する
                  </button>
                  <button type="button" disabled={busy} onclick={() => (editSeat = -1)}>
                    取消
                  </button>
                </div>
                {#if room.round > 1 || !alone}
                  <small class="muted">
                    {#if room.round > 1}連戦は終了し、通算勝数はリセットされます。{/if}{#if !alone}ほかの参加者の準備を解除します。{/if}
                  </small>
                {/if}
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
        <form
          class="row invite"
          onsubmit={(event) => {
            event.preventDefault()
            rename()
          }}
        >
          <input aria-label="新しいゲスト名" bind:value={guestName} maxlength="24" required />
          <button disabled={busy}>保存</button>
          <button type="button" onclick={() => (renaming = false)}>取消</button>
        </form>
      {/if}
      {#if mine}
        {#if ratedBotGame(room)}
          <small class="muted">{ratedBotNotice(cfg.clock)}</small>
        {/if}
        <div class="spread action">
          {#if owner}
            {#if room.players.length === 1 || !ready}
              <small class="muted">
                {room.players.length === 1
                  ? '対局相手を招待するか、botを追加してください。'
                  : 'ほかの人の準備を待っています。'}
              </small>
            {/if}
            <button class="primary start" disabled={busy || !ready} onclick={() => send('start')}>
              {room.eventPreset ? '対局を始める' : '対局開始'}
            </button>
          {:else}
            {#if room.tournament}
              <small class="muted">全員が準備完了すると自動で開始します。</small>
            {/if}
            <button
              class:primary={!mine.ready}
              disabled={busy}
              onclick={() => send('ready', { ready: !mine?.ready })}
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
            onclick={async () => {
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
          {#if owner}<button disabled={busy} onclick={() => (configuring = true)}>
              <Settings size={16} />設定を変更
            </button>{/if}
        </div>
        <div>
          <strong>{room.label}</strong>
          {#if room.eventPreset}<small class="tag">自作プリセット</small>
          {:else if !room.official}<small class="warning">改変あり</small>{/if}
        </div>
        <dl>
          <dt>時計</dt>
          <dd>{clockLabel(cfg.clock, ratedBotGame(room))}</dd>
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
              <dd>{featureDescriptions.dealAll.name}</dd>
            {:else}
              <dd>{settings.handSize}枚</dd>
            {/if}
            {#if hasRule(settings, 'penalty')}
              <dt>誤宣言</dt>
              <dd>{penaltyText(settings)}</dd>
            {/if}
            {#if hasRule(settings, 'exchange') && room.previous.length}
              <dt>札交換</dt>
              <dd>{exchangeLabel(settings)}</dd>
            {/if}
            {#if room.players.length >= 2 && !plan.warning && (!room.official || room.round > 1)}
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
          {#if !room.eventPreset}<button disabled={busy} onclick={() => openRules('trial')}>
              試し対局
            </button>
            <button disabled={busy} onclick={() => openRules('edit')}>複製して編集</button>{/if}
        </div>
        {#if !room.official && !room.eventPreset}
          <small class="muted">待合室の設定や参加者は変わりません。</small>
        {/if}
        {#if mine || spectator}
          <StreamLinks {room} accessKey={key} />
        {/if}
        {#if mine}
          <section>
            <h3>部屋テンプレートに保存</h3>
            <SaveTemplate {room} {send} {busy} />
          </section>
        {/if}
      </div>
    </section>
    {#if room.chat}
      {#key room.key + ':' + cfg.ranked}
        <div class="stack"><Chat {room} {send} {busy} messages={room.chat} /></div>
      {/key}
    {/if}
  </div>
  <div class="spread">
    <a href="#/play">ロビーに戻る</a>
    {#if mine && !room.tournament}<button
        onclick={() => send('leave', { expectedPhase: 'waiting' })}
        disabled={busy}
      >
        退室
      </button>{/if}
  </div>
</div>
{#if configuring && owner}
  <Configure
    {room}
    {reload}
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
  .action button {
    margin-left: auto;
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
