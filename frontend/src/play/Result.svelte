<script lang="ts">
  import { Download, FileImage } from 'lucide-svelte'
  import { me, numberInfo, toast } from '../app'
  import { rematch, type Active, type Send } from './api'
  import { saveScore, saveImage } from './download'
  import Chat from './Chat.svelte'
  import Share from './Share.svelte'
  export let room: Active
  export let busy: boolean
  export let send: Send
  export let secret: string

  let opening = false
  $: view = room.view
  $: privateKey = room.config.access === 'private' ? '/' + (room.key || secret) : ''
  $: replay = '/replay/' + room.id + '/' + (room.practiceFrom || 0) + privateKey
  $: own = room.result?.[$me.id]
  $: mine = view.log
    .slice(room.practiceFrom || 0)
    .filter((m) => m.seat === room.me && !m.penalty && m.value && m.value !== 'X')
  $: values = Array.from(new Set(mine.map((m) => m.value)))
  $: classic = room.config.settings.preset === 'classic'
  $: replayable = room.me !== null && !room.tournament && !room.practice
  async function again() {
    opening = true
    try {
      await rematch(room.id)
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
      <small class="muted">{room.label} ・ 第{room.round}局 ・ {view.log.length}手</small>
    </div>
    <div class="row">
      <a href={'#' + replay} class="button" class:primary={!replayable}>局後検討</a>
      {#if replayable}
        <button class="primary" disabled={opening} on:click={again}>
          {room.rematch ? '再戦の部屋へ' : '再戦'}
        </button>
      {/if}
    </div>
  </div>
  <div class="layout">
    <div class="page">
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
      {#if room.me !== null && !classic}
        <section class="panel stack">
          <h2>{room.practice ? '練習で出した数' : '今日の出会い'}</h2>
          <div class="row">
            {#each values as value}
              <button class="number" on:click={() => numberInfo(value)}>{value}</button>
            {:else}<small class="muted">この対局で出した数はありません。</small>{/each}
          </div>
          {#if own?.hnp?.length}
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
          {#if own?.discoveries?.length}
            <div class="row">
              <b class="found">新種発見</b>
              {#each own.discoveries as value}<button
                  class="link number"
                  on:click={() => numberInfo(value)}
                >
                  {value}
                </button>{/each}
            </div>
          {/if}
          {#if own?.achievements?.length}
            <h3>獲得した実績</h3>
            <div class="row">
              {#each own.achievements as name}<strong class="accent">{name}</strong>{/each}
            </div>
          {/if}
          {#if $me.guest}<small>
              <a href="#/user">アカウントを登録</a>すると、今日の記録を引き継げます。
            </small>{/if}
        </section>
      {/if}
      <section class="stack">
        <h2>数譜と共有</h2>
        <div class="row">
          <button on:click={() => saveScore(room)}><Download size={16} />数譜を保存</button>
          <button on:click={() => saveImage(room).catch((e) => toast(e.message, true))}>
            <FileImage size={16} />結果画像を保存
          </button>
          <Share path={replay} label="リプレイリンク" share />
        </div>
        {#if privateKey}<small class="muted">
            招待制の卓です。このリンクを知っている人は全員の手札を見られます。
          </small>{/if}
        <details>
          <summary>数譜を表示</summary>
          <pre class="scroll">{room.score}</pre>
        </details>
      </section>
    </div>
    {#if room.chat && room.players.filter((p) => !p.level).length > 1}
      <aside class="stack"><Chat {room} {send} {busy} messages={room.chat} /></aside>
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
  .winner {
    color: var(--accent);
    font-weight: 700;
  }
  .found {
    padding: 4px 8px;
    background: var(--tertiary);
    color: var(--on-tertiary);
    border-radius: var(--radius);
  }
  .number {
    font-size: var(--md);
    overflow-wrap: anywhere;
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
