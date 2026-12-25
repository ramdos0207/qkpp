<script lang="ts">
  import { me } from '../app'
  import Share from '../play/Share.svelte'
  import { query, mutate } from '../query'
  import { downloadCalendar } from './calendar'
  import { labels, tablePath, type EventDetail } from './model'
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
  let saving = $state(false)
  let sawEnd = $state(false)
  const current = $derived($details.data)
  const host = $derived(current?.owner.id === $me.id)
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
  const roundTables = $derived(
    current?.tables.filter((t) => t.round === current?.round && t.players.length === 2) || [],
  )
  const missing = $derived(roundTables.filter((t) => !t.winner))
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
        <strong>第{current.round}回戦 / 全{current.rounds}回戦</strong>
        {#if playing}
          <span>
            結果確定　<span class="num">
              {roundTables.length - missing.length} / {roundTables.length}
            </span> 卓
          </span>
          {#if invited}
            <a class="button primary" href={tablePath(id, invited, $me.id)}>
              第{invited.table}卓 {invited.role}
              {current.onsite ? '審判・記録' : '卓に入る'}
            </a>
          {/if}
        {:else if ended}
          <span>{team ? current.qualified + 'クラブ' : current.qualified + '人'}参加</span>
        {/if}
      {/if}
    </div>
  </div>
  {#if host && (open || playing)}
    <div class="stack">
      <div class="row">
        <button
          class:primary={current.canAdvance}
          disabled={saving || !current.canAdvance}
          onclick={() => current && advance(current)}
        >
          {open ? '大会開始' : '次の回戦へ'}
        </button>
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
          現在の回戦に限り、大会終了前まで結果を訂正できます。
        </small>{/if}
    </div>
  {/if}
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
      <h2>参加者</h2>
      {#each entries as entry (entry.user.id)}
        <div class="spread">
          <a href={'#/user/' + entry.user.handle}>{names.get(entry.user.id)}</a>
          <div class="row">
            <b class:accent={entry.checked && entry.eligible}>
              {!entry.eligible ? '参加条件外' : entry.checked ? '受付済み' : '未受付'}
            </b>
            {#if host && open}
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
  .about {
    white-space: pre-wrap;
  }
</style>
