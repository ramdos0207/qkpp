<script lang="ts">
  import { onMount } from 'svelte'
  import { cached, me as user, online, prefs, remember, sound } from '../app'
  import { timeToWarn, vibrate } from './alerts'
  import { hasRule, isClassic } from '../rules/types'
  import { moduleName, ruleNames } from './setup'
  import { opening } from './mode'
  import type { Active, Send } from './api'
  import { clockLabel } from './api'
  import Chat from './Chat.svelte'
  import Share from './Share.svelte'
  import Stage from './Stage.svelte'
  import Surface from './Surface.svelte'
  import Score from './Score.svelte'
  import RuleDetails from './RuleDetails.svelte'
  import RuleLink from './RuleLink.svelte'
  import { notable } from './guide'
  import Hand from './Hand.svelte'

  export let room: Active
  export let clockOffset: number
  export let overlay: boolean
  export let secret: string
  export let busy: boolean
  export let syncing: boolean
  export let send: Send

  let now = Date.now()
  let warned = 0
  onMount(() => {
    const interval = window.setInterval(() => (now = Date.now()), 200)
    return () => clearInterval(interval)
  })
  $: me = room.me
  $: playing = me !== null && !room.view.rank.includes(me) && !room.view.left.includes(me)
  $: botsOnly =
    room.paused &&
    room.players.every(
      (p, i) => p.level || room.view.rank.includes(i) || room.view.left.includes(i),
    )
  $: key = room.config.access === 'private' ? '/' + (room.key || secret) : ''
  $: config = room.config
  $: latest = room.view.log.at(-1)
  $: solo = room.players.filter((p) => !p.level).length === 1
  $: settings = config.settings
  $: deadline = room.timer?.deadline
  $: if (
    $online &&
    !syncing &&
    playing &&
    me === room.view.turn &&
    !room.paused &&
    !overlay &&
    timeToWarn(deadline, now + clockOffset, $prefs.countdown, warned)
  )
    warn(deadline)

  function warn(until: number) {
    warned = until
    // Drawing a card, reloading the tab and reconnecting must not repeat a
    // warning for the same turn. Retain only recent warning keys.
    const key = room.id + '.' + me
    const recent = cached<Record<string, number>>('turnWarnings', {})
    if (recent[key] === until) return
    const entries = Object.entries(recent)
      .filter(([name]) => name !== key)
      .slice(-31)
    remember('turnWarnings', { ...Object.fromEntries(entries), [key]: until })
    sound('clock')
    vibrate($prefs)
  }

  async function resign() {
    if (confirm('途中退出すると負けになります。退出しますか？'))
      await send('leave', { expectedPhase: 'playing' })
  }
</script>

{#if overlay}
  {#if !room.official}
    <div class="overlay-note">
      <b>{room.label}</b>　{notable(settings).slice(0, 3).join('・')}
    </div>
  {/if}
  <Stage
    view={room.view}
    players={room.players}
    {config}
    timer={room.timer}
    now={now + clockOffset}
    {syncing}
    delayed={room.delay > 0}
    paused={room.paused}
  />
{:else}
  <div class="stack table">
    <div class="spread">
      <div class="row">
        <h1>{me === null ? '観戦 ・ ' : ''}{room.label}</h1>
        {#if me === null && room.players.some((p) => p.uid === $user.id)}
          <a href={'#/room/' + room.id}>自分の席に戻る</a>
        {/if}
        {#if room.practice}<span class="tag">
            {room.practiceFrom ? room.practiceFrom + '手後から' : ''}指し直し
          </span>{/if}
        {#if room.tournament}<span class="tag">大会</span>{/if}
        {#if config.ranked}<span class="tag">レート戦</span>{/if}
        {#if !room.official}
          <span class="tag">改変あり</span>
          <RuleLink {room} reuse={me === null} />
        {/if}
        {#if settings.openHands}<span class="tag">手札公開</span>{/if}
        {#if room.round > 1}<small>第{room.round}局</small>{/if}
      </div>
      <small class="muted">{clockLabel(config.clock)}</small>
    </div>
    <Surface {room} {busy} {send} {syncing} now={now + clockOffset}>
      {#if room.paused}
        <div class="panel stack" role="status">
          {#if botsOnly}
            <p>
              残ったbotが2巡続けて場に札を出せなかったため、対局を休止しました。現在の手札と順位から再開できます。同じ状態が2巡続けば、再び休止します。
            </p>
          {:else}
            <p>
              対局者の切断と時間切れが続いたため、対局を休止しました。対局者が戻ると再開します。
            </p>
          {/if}
          {#if playing || (botsOnly && me !== null)}
            <button class="primary" disabled={busy} on:click={() => send('resume')}>
              対局を再開
            </button>
          {/if}
        </div>
      {/if}
      {#if playing}
        {#if latest?.penalty && latest.seat === me}
          <div class="error" role="alert">
            {latest.drawn.length
              ? '誤宣言で' + latest.drawn.length + '枚引きました。'
              : '誤宣言で手番を消費しました。'}札を選び直してください。
          </div>
        {/if}
        <Hand {room} {send} {busy} {syncing} now={now + clockOffset} />
      {:else if me !== null}
        <p>
          {room.view.left.includes(me) ? '途中退出しました。' : '上がりました。'} 残りの人の対局を観戦できます。
        </p>
      {:else if room.delay}
        <small class="muted">この対局は公平のため2手遅らせて配信しています。</small>
      {/if}
      <svelte:fragment slot="side">
        <Score {room} />
        {#if room.chat && !solo}
          <Chat {room} {send} {busy} messages={room.chat} />
        {:else if !settings.modules.length}
          <section class="rules">
            <h2>この卓のルール</h2>
            {#if settings.systemRules}
              <p>{opening(settings)}。</p>
              <p>{ruleNames(settings) || '場の枚数や強さに制限はありません。'}</p>
            {:else if isClassic(settings)}
              <p>同じ数字の組か、同じスートで3枚以上続く階段を出します。</p>
              <p>8切り・3スペ返し・階段革命があります。</p>
            {:else}
              <p>
                場と同じ枚数で{room.view.revolution
                  ? '小さい'
                  : '大きい'}数を出します。{settings.base !== 10
                  ? settings.base + '進数で数を作ります。'
                  : ''}
              </p>
              <p><b>X</b>　1枚で出すとすぐ場が流れます。</p>
              {#if hasRule(settings, 'cut57')}<p>
                  <b class="num">57</b>　場を流し、続けて出せます。
                </p>{/if}
              {#if hasRule(settings, 'revolution1729')}<p>
                  <b class="num">1729</b>　強さの順が逆になります。
                </p>{/if}
              {#if hasRule(settings, 'factors')}<p>
                  <b>合成数出し</b>　残りの札で素因数分解の式を作ると、式の札も出せます。
                </p>{/if}
              {#if settings.penalty !== 0}<p class="muted">
                  誤宣言したら、{settings.penalty < 0
                    ? '出した枚数'
                    : settings.penalty + '枚'}だけ引きます。
                </p>{/if}
            {/if}
          </section>
        {/if}
        {#if settings.modules.length}
          <div class="rules">
            <h2>追加ルール</h2>
            {#each settings.modules as mod}<b>{moduleName(mod)}</b>{/each}
            <RuleDetails {settings} />
          </div>
        {:else}
          <RuleDetails {settings} />
        {/if}
        <details>
          <summary>観戦・配信リンク</summary>
          <div class="links stack">
            <Share path={'/watch/' + room.id + key} label="観戦リンク" />
            <Share path={'/overlay/' + room.id + key} label="配信用リンク" />
            <a href={'#/overlay/' + room.id + key} target="_blank" rel="noopener">
              配信用画面を開く
            </a>
          </div>
        </details>
        <div class="spread">
          <a href="#/play">ロビーに戻る</a>
          {#if playing}<button disabled={busy} on:click={resign} class="danger">
              途中退出
            </button>{/if}
        </div>
      </svelte:fragment>
    </Surface>
  </div>
{/if}

<style>
  .overlay-note {
    background: var(--bg);
    font-size: var(--sm);
    padding: 8px 12px;
    border-radius: var(--radius);
    white-space: nowrap;
    text-overflow: ellipsis;
    overflow: hidden;
    margin-bottom: 8px;
  }
  .table {
    gap: 12px;
  }
  .rules {
    display: grid;
    gap: 8px;
    padding: 16px;
    background: var(--surface);
    border-radius: var(--large-radius);
  }
  .rules h2 {
    font-size: var(--md);
  }
  .links {
    margin-top: 12px;
    gap: 8px;
  }
  @media (max-width: 767px) {
    h1 {
      font-size: var(--lg);
    }
  }
</style>
