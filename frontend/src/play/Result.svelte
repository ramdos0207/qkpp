<script lang="ts">
  import { cardsOnly } from './mode'
  import { features } from '../features'
  import { Download, FileImage } from 'lucide-svelte'
  import { me, numberInfo, toast } from '../app'
  import { previousResult, rematch, type Active, type Send } from './api'
  import { saveScore, saveImage } from './download'
  import Chat from './Chat.svelte'
  import { highlights } from './highlights'
  import { disqualified, extraDrawLabel } from './draft'
  import { replayPath } from './replay'
  import Played from './Played.svelte'
  import HandFlow from './HandFlow.svelte'
  import ResultImage from './ResultImage.svelte'
  import SaveTemplate from './SaveTemplate.svelte'
  import PracticeMove from '../numbers/PracticeMove.svelte'
  import Share from './Share.svelte'
  import RuleLink from './RuleLink.svelte'
  export let room: Active
  export let busy: boolean
  export let send: Send
  export let secret: string

  let opening = false
  let anonymous = room.config.access !== 'public'
  let saving = false
  let customizing = false
  $: moments = highlights(room)
  $: chat = room.chat && (room.chat.length > 0 || room.players.filter((p) => !p.level).length > 1)
  async function image() {
    saving = true
    try {
      await saveImage(room, anonymous)
    } catch (e) {
      toast((e as Error).message, true)
    } finally {
      saving = false
    }
  }
  $: view = room.view
  $: privateKey = room.config.access === 'private' ? room.key || secret : ''
  $: replay = replayPath(room.id, room.practiceFrom || 0, false, privateKey)
  $: own = room.result?.[$me.id]
  $: mine = view.log
    .slice(room.practiceFrom || 0)
    .filter((m) => m.seat === room.me && !m.penalty && m.value && m.value !== 'X')
  $: values = Array.from(new Set(mine.map((m) => m.value)))
  $: classic = cardsOnly(room.config.settings)
  $: rematchEnabled =
    !room.tournament && !room.practice && (features.clubs || room.config.access !== 'club')
  $: replayable = rematchEnabled && room.me !== null && room.players[room.me].uid === $me.id
  $: quick =
    replayable &&
    !room.rematch &&
    !room.config.ranked &&
    room.players.every((p, i) => i === room.me || p.level > 0)
  async function again(immediate = false) {
    if (busy || opening) return
    opening = true
    try {
      await rematch(room, immediate)
    } catch (e) {
      toast((e as Error).message, true)
    } finally {
      opening = false
    }
  }
</script>

<div class="page">
  <div class="spread">
    <div>
      <h1>対局結果</h1>
      <div class="row">
        <small class="muted">{room.label} ・ 第{room.round}局 ・ {view.log.length}手</small>
        {#if room.previousId}
          <small><a href={previousResult(room)}>第{room.round - 1}局の結果</a></small>
        {/if}
        <RuleLink {room} compact reuse />
      </div>
    </div>
    <div class="row">
      <a href={'#' + replay} class="button" class:primary={!replayable}>局後検討</a>
      {#if replayable}
        {#if quick}
          <button class="primary" disabled={opening || busy} on:click={() => again(true)}>
            すぐに再戦
          </button>
        {/if}
        <button class:primary={!quick} disabled={opening || busy} on:click={() => again()}>
          {room.rematch ? '再戦の部屋へ' : quick ? '設定を変えて再戦' : '再戦'}
        </button>
      {:else if room.me === null && room.players.some((p) => p.uid === $me.id)}
        <a class="button" href={'#/room/' + room.id}>自分の結果を見る</a>
      {:else if rematchEnabled && room.me === null && room.rematch}
        <a class="button" href={'#/watch/' + room.rematch}>再戦を観戦</a>
      {/if}
    </div>
  </div>
  <div class="layout" class:solo={!moments.length && !chat}>
    <div class="page">
      <div class="scroll">
        <table>
          <thead>
            <tr>
              <th>順位</th><th>プレイヤー</th><th>残り</th>{#if room.config.ranked}<th>
                  レート差
                </th>{/if}{#if room.round > 1}<th>通算</th>{/if}
            </tr>
          </thead>
          <tbody>
            {#each view.rank as seat, i}
              {@const player = room.players[seat]}
              {@const delta = room.result?.[player.uid]?.delta}
              <tr class:winner={view.team ? i < 2 : i === 0}>
                <td class="num"><strong>{(view.team ? Math.floor(i / 2) : i) + 1}位</strong></td>
                <td>
                  {#if view.team}<span class="tag">{seat % 2 ? 'B' : 'A'}組</span>{/if}
                  {#if player.handle}<a href={'#/user/' + player.handle}>
                      {player.name}
                    </a>{:else}{player.name}{/if}
                  {#if seat === room.me}<small>（自分）</small>{/if}
                  {#if player.level && room.config.ranked}<span class="tag">bot</span>{/if}
                  {#if view.left.includes(seat)}<span class="tag">退出</span>{/if}
                  {#if disqualified(view, seat)}
                    <span class="tag">Xの1枚出しが3回続いたため失格</span>
                  {/if}
                </td>
                <td class="num">{view.hands[seat].length}枚</td>
                {#if room.config.ranked}<td class="num">
                    {delta === undefined ? '—' : (delta > 0 ? '+' : '') + delta}
                  </td>{/if}
                {#if room.round > 1}<td class="num">{player.wins}勝</td>{/if}
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
      <HandFlow {room} {privateKey} />
      {#if replayable}
        <details>
          <summary>部屋テンプレートに保存</summary>
          <SaveTemplate {room} {send} {busy} fromResult />
        </details>
      {/if}
      {#if room.me !== null && !classic}
        <section class="panel stack">
          <h2>{room.practice ? '練習で出した数' : '今日の出会い'}</h2>
          <div class="row">
            {#each values as value}
              <button class="number" on:click={() => numberInfo(value)}>{value}</button>
            {:else}<small class="muted">この対局で出した数はありません。</small>{/each}
          </div>
          {#if features.stats && own?.hnp?.length}
            <div class="row">
              <b>初めて出した素数（HNP）</b>
              {#each own.hnp as value}<button
                  class="link number"
                  on:click={() => numberInfo(value)}
                >
                  {value}
                </button>{/each}
            </div>
          {/if}
          {#if features.stats && own?.discoveries?.length}
            <div class="row">
              <b class="status-dot">新種発見</b>
              {#each own.discoveries as value}<button
                  class="link number"
                  on:click={() => numberInfo(value)}
                >
                  {value}
                </button>{/each}
            </div>
          {/if}
          {#if features.stats && own?.achievements?.length}
            <h3>獲得した実績</h3>
            <div class="row">
              {#each own.achievements as name}<strong class="accent">{name}</strong>{/each}
            </div>
          {/if}
          {#if $me.guest && !room.practice}<small>
              <a href="#/user">アカウントを登録</a>すると、今日の記録を引き継げます。
            </small>{/if}
        </section>
      {/if}
      <section class="stack">
        <h2>数譜と共有</h2>
        <div class="row">
          <button on:click={() => saveScore(room)}><Download size={16} />数譜を保存</button>
          <button on:click={image} disabled={saving}>
            <FileImage size={16} />結果画像を保存
          </button>
          <button on:click={() => (customizing = true)}>画像を編集</button>
          <Share path={replay} label="リプレイリンク" share />
        </div>
        <label class="check">
          <input type="checkbox" bind:checked={anonymous} />結果画像で名前を伏せる
        </label>
        {#if customizing}
          <ResultImage {room} {anonymous} close={() => (customizing = false)} />
        {/if}
        {#if privateKey}<small class="muted">
            招待制の卓です。このリンクを知っている人は全員の手札を見られます。
          </small>{/if}
        <details>
          <summary>数譜を表示</summary>
          <pre class="scroll">{room.score}</pre>
        </details>
      </section>
    </div>
    {#if moments.length || chat}
      <aside class="page">
        {#if moments.length}
          <section class="stack highlights">
            <h2>この局を振り返る</h2>
            {#each moments as moment}
              {@const m = moment.move}
              <article>
                <div class="spread">
                  <h3 class:error={m.penalty}>{moment.label}</h3>
                  <small class="muted num">{moment.count}枚</small>
                </div>
                <small>{room.players[m.seat].name}</small>
                {#if m.drawTo != null}
                  <small>{extraDrawLabel(m, room.players)}</small>
                {/if}
                <Played action={m.action} {classic} base={room.config.settings.base} size={40} />
                <a href={'#' + replayPath(room.id, moment.index, false, privateKey)}>
                  {moment.index + 1}手目を検討
                </a>
                {#if room.me === m.seat}
                  <PracticeMove
                    move={m}
                    settings={room.config.settings}
                    reverse={view.log[moment.index - 1]?.revolution ?? false}
                    newTab
                  />
                {/if}
              </article>
            {/each}
          </section>
        {/if}
        {#if chat && room.chat}<Chat {room} {send} {busy} messages={room.chat} />{/if}
      </aside>
    {/if}
  </div>
  <div class="spread"><a href="#/play">ロビーに戻る</a><a href="#/history">対局履歴</a></div>
</div>

<style>
  .layout {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(240px, 28%);
    gap: 32px;
  }
  .layout.solo {
    grid-template-columns: minmax(0, 1fr);
  }
  .highlights {
    gap: 12px;
  }
  article {
    padding-bottom: 12px;
    border-bottom: 2px solid var(--line);
    font-size: var(--lg);
    min-width: 0;
  }
  article a {
    display: inline-block;
    margin-top: 8px;
    font-size: var(--sm);
  }
  .winner {
    color: var(--accent);
    font-weight: 700;
  }
  .number {
    font-size: var(--md);
    letter-spacing: 0;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
    max-width: 100%;
    overflow-x: auto;
    justify-content: flex-start;
  }
  pre {
    font-family: inherit;
    letter-spacing: 0;
    font-variant-numeric: tabular-nums;
    padding: 16px;
    background: var(--surface);
    margin-top: 8px;
  }
  @media (max-width: 767px) {
    .layout {
      grid-template-columns: minmax(0, 1fr);
    }
    table {
      font-size: var(--sm);
    }
  }
</style>
