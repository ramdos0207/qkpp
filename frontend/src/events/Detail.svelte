<script lang="ts">
  import { me } from '../app'
  import Share from '../play/Share.svelte'
  import { query, mutate } from '../query'
  import { downloadCalendar } from './calendar'
  import { labels, tablePath, type EventDetail } from './model'
  import { clockLabel, accessLabels } from '../play/api'
  import { profiles } from '../play/bots'
  import RuleGuide from '../play/RuleGuide.svelte'
  import Create from './Create.svelte'
  import Hosts from './Hosts.svelte'
  import Chat from './Chat.svelte'
  import Overview from './Overview.svelte'
  import Registration from './Registration.svelte'
  import Rosters from './Rosters.svelte'
  import Tables from './Tables.svelte'
  import Scores from './Scores.svelte'

  interface Props {
    id: string
  }

  let { id }: Props = $props()
  const details = $derived(query<EventDetail>('events.get', { id }))
  let panel = $state('matches')
  let editing = $state(false)
  let guide = $state(false)
  let level = $state(3)
  let saving = $state(false)
  let sawEnd = $state(false)
  const current = $derived($details.data)
  const host = $derived(!!current?.host)
  const entries = $derived(current?.entrants || [])
  const names = $derived(labels(entries.map((p) => p.user)))
  const open = $derived(current?.status === 'open')
  const playing = $derived(current?.status === 'playing')
  const ended = $derived(current?.status === 'ended')
  $effect(() => {
    if (ended && !sawEnd) {
      panel = 'standings'
      sawEnd = true
    }
  })
  const team = $derived(!!current && current.teamSize > 1)
  const mine = $derived(current?.teams.find((t) => t.members.includes($me.id)))
  const league = $derived(current?.mode === 'league')
  const competing = $derived(
    current?.standings.some((p) => p.user.id === $me.id) && !current.withdrawn.includes($me.id),
  )
  const roundTables = $derived(
    current?.tables.filter(
      (t) => (league || t.round === current?.round) && t.players.length === 2,
    ) || [],
  )
  const missing = $derived(roundTables.filter((t) => !t.winner && !t.forfeit))
  const invited = $derived(missing.find((t) => t.players.includes($me.id)))

  async function change(op: string, args: object = {}, success = '') {
    if (saving) return
    saving = true
    const response = await mutate('events.' + op, { id, ...args }, success)
    if (response && op === 'advance') panel = 'matches'
    saving = false
  }
  function advance(event: EventDetail) {
    const prompt = event.round
      ? '次の回戦の組み合わせを決めますか？'
      : team
        ? '全員がチェックインした' +
          event.qualified +
          'クラブで大会を開始しますか？ 出場順は以後変更できません。'
        : 'チェックイン済みの' + event.qualified + '人で大会を開始しますか？'
    if (confirm(prompt)) void change('advance')
  }
</script>

{#if $details.error}<p class="error" role="alert">{$details.error}</p>
{:else if !current}<p class="muted">大会を読み込んでいます。</p>
{:else if host && open && editing}
  <h2>大会の設定を変更</h2>
  <Create event={current} close={() => (editing = false)} />
{:else}
  <div class="panel stack">
    <div class="spread">
      <Overview event={current} />
      <div class="row">
        {#if open}
          <button onclick={() => current && downloadCalendar(current)}>カレンダーに保存</button>
        {/if}
        <Share path={'/events/' + id} label="大会リンク" share />
      </div>
    </div>
    <div class="row">
      <button class="link" onclick={() => (guide = true)}>ルールを確認</button>
      {#if !current.onsite}
        <small>
          {accessLabels[current.config.access]} ・ {current.config.ranked
            ? 'レート戦'
            : '非レート戦'} ・ {clockLabel(current.config.clock)} ・ 先手 {current.config.first ===
          null
            ? 'ランダム'
            : '第' + (current.config.first + 1) + '席'}
        </small>
      {/if}
    </div>
    {#if guide}<RuleGuide
        settings={current.config.settings}
        event={current.eventPreset}
        close={() => (guide = false)}
      />{/if}
    {#if current.about}<p class="about">{current.about}</p>{/if}
    <div class="spread">
      {#if open}
        <strong>
          {#if team}{current.teamCount}クラブ登録 ・ {current.qualified}クラブ受付済み
          {:else}{current.entries}人登録 ・ {current.checked}人チェックイン{/if}
        </strong>
        <div class="row">
          {#if $me.guest}
            <a href="#/user/login">ログインして参加</a>
          {:else if current.joined}
            {#if mine}<strong>
                {mine.name}　{current.roles[mine.members.indexOf($me.id)]}
              </strong>{/if}
            <button
              class:primary={!current.ready}
              disabled={saving}
              onclick={() => change('check', { checked: !current?.ready })}
            >
              {current.ready ? 'チェックイン取消' : 'チェックイン'}
            </button>
            <button
              disabled={saving}
              onclick={() =>
                confirm('参加登録を取り消しますか？') && change('enter', { enter: false })}
            >
              {team ? '選手を辞退' : '登録を取り消す'}
            </button>
          {:else if !team}
            <button
              class="primary"
              disabled={saving}
              onclick={() => change('enter', { enter: true })}
            >
              参加登録
            </button>
          {/if}
        </div>
      {:else if current.round}
        {#if league}<strong>総当たり戦 ・ 全{current.rounds}回戦</strong>
        {:else}<strong>第{current.round}回戦 / 全{current.rounds}回戦</strong>{/if}
        {#if playing}
          <span>
            {league ? '組み合わせ済みの卓の' : ''}結果確定　<span class="num">
              {roundTables.length - missing.length} / {roundTables.length}
            </span> 卓
          </span>
          {#if invited}
            <a class="button primary" href={tablePath(id, invited, $me.id)}>
              第{invited.round}回戦 第{invited.table}卓 {invited.role}
              {current.onsite ? '審判・記録' : '卓に入る'}
            </a>
          {/if}
          {#if competing}
            <button
              class="danger"
              disabled={saving}
              onclick={() =>
                confirm(
                  '大会を途中棄権しますか？ 進行中の卓は投了になります。' +
                    (team
                      ? '以降は自分の担当卓だけ不戦敗になります。'
                      : '以降の対戦は組まれません。'),
                ) && change('withdraw')}
            >
              途中棄権
            </button>
          {:else if current.withdrawn.includes($me.id)}<strong>棄権済み</strong>{/if}
        {:else if ended}
          <span>{team ? current.qualified + 'クラブ' : current.qualified + '人'}参加</span>
        {/if}
      {/if}
    </div>
  </div>
  {#if host && (open || playing)}
    <div class="stack">
      <div class="row">
        {#if open || !league || current.canAdvance}
          <button
            class:primary={current.canAdvance}
            disabled={saving || !current.canAdvance}
            onclick={() => current && advance(current)}
          >
            {open ? '大会開始' : '次の回戦へ'}
          </button>{/if}
        {#if open}<button disabled={saving} onclick={() => (editing = true)}>
            大会の設定を変更
          </button>{/if}
        <button
          disabled={saving || !current.entries}
          onclick={() => change('notify', {}, '参加者に通知しました。')}
        >
          参加者を呼び出す
        </button>
        {#if open}
          <button
            class="danger"
            disabled={saving}
            onclick={() => confirm('大会を中止しますか？') && change('cancel')}
          >
            大会を中止
          </button>
        {/if}
      </div>
      {#if open && !current.canAdvance}<small class="muted">
          {team
            ? '2クラブ以上の全選手がチェックインすると開始できます。受付が終わったクラブだけが出場します。'
            : '2人以上のチェックイン後に開始できます。未受付の選手は組み合わせに含めません。'}
        </small>
      {:else if playing && current.onsite}<small class="muted">
          {league
            ? '大会終了前に卓の結果を訂正できます。'
            : '現在の回戦に限り、大会終了前まで結果を訂正できます。'}
        </small>{/if}
      <Hosts event={current} {change} {saving} />
    </div>
  {/if}
  {#if current.chat}{#key $me.id}<Chat event={current} />{/key}{/if}
  {#if current.round}
    <div class="tabs">
      <button class:active={panel === 'matches'} onclick={() => (panel = 'matches')}>
        {current.mode === 'knockout' ? 'トーナメント表' : '組み合わせ'}
      </button>
      <button class:active={panel === 'standings'} onclick={() => (panel = 'standings')}>
        順位表
      </button>
      {#if team}<button class:active={panel === 'rosters'} onclick={() => (panel = 'rosters')}>
          出場選手
        </button>{/if}
    </div>
    {#if panel === 'matches'}
      <Tables event={current} {host} {saving} {change} {names} />
    {:else if panel === 'standings'}
      <Scores event={current} {names} />
    {:else}
      <Rosters event={current} {host} {saving} {change} {names} />
    {/if}
  {:else if team}
    {#if open && !$me.guest}
      <Registration event={current} {saving} {change} />
    {/if}
    <Rosters event={current} {host} {saving} {change} {names} />
  {:else}
    <section class="stack">
      <div class="spread">
        <h2>参加者</h2>
        {#if open && host && !current.onsite}
          <div class="row bots">
            <select aria-label="botの強さ" bind:value={level}>
              {#each profiles as profile}<option value={profile.level}>
                  {profile.name}
                </option>{/each}
            </select>
            <button disabled={saving} onclick={() => change('bot', { level })}>botを追加</button>
          </div>
        {/if}
      </div>
      {#each entries as entry (entry.user.id)}
        <div class="spread">
          {#if entry.level}<span>{entry.user.name}</span>{:else}<a
              href={'#/user/' + entry.user.handle}
            >
              {names.get(entry.user.id)}
            </a>{/if}
          <div class="row">
            <b class:accent={entry.checked && entry.eligible}>
              {!entry.eligible ? '参加条件外' : entry.checked ? '受付済み' : '未受付'}
            </b>
            {#if host && open && entry.level}
              <button disabled={saving} onclick={() => change('bot', { uid: entry.user.id })}>
                botを外す
              </button>
            {:else if host && open}
              <button
                disabled={saving || !entry.eligible}
                onclick={() => change('check', { uid: entry.user.id, checked: !entry.checked })}
              >
                {entry.checked ? '取消' : '受付'}
              </button>
            {/if}
          </div>
        </div>
      {:else}<small class="muted">参加者はまだいません。</small>{/each}
    </section>
  {/if}
{/if}

<style>
  .bots select {
    width: auto;
  }
  .about {
    white-space: pre-wrap;
  }
</style>
