<script lang="ts">
  import { me, route, go, dateText, toast, type Identity } from './app'
  import { query, mutate } from './query'
  import { certificate } from './certificate'
  import { presets, type Preset } from './rules/types'
  import { Download, Plus, Copy } from 'lucide-svelte'

  const modes = { knockout: 'トーナメント', league: 'リーグ', swiss: 'スイス式' }
  const status = { open: '受付中', playing: '進行中', ended: '終了', cancelled: '中止' }
  type Table = {
    id: string
    table: number
    round: number
    players: string[]
    room: string
    winner: string
    forfeit?: boolean
  }
  type Standing = { user: Identity; wins: number; losses: number; tie: number }
  type EventInfo = {
    id: string
    name: string
    owner: Identity
    start: number
    status: keyof typeof status
    entries: number
    checked: number
    round: number
    rounds: number
    onsite: boolean
    venue: string
    mode: keyof typeof modes
    preset: Preset
    club: string
    joined: boolean
    ready: boolean
    canAdvance: boolean
  }
  type EventDetail = EventInfo & {
    about: string
    entrants: { user: Identity; checked: boolean }[]
    tables: Table[]
    standings: Standing[]
  }
  const list = query<EventInfo[]>('events.list')
  let name = '',
    about = '',
    venue = '',
    club = ''
  let mode: keyof typeof modes = 'knockout'
  let preset: Preset = 'standard'
  let rounds = 4
  let onsite = false
  let saving = false
  let start = new Date(Date.now() + 3600000 - new Date().getTimezoneOffset() * 60000)
    .toISOString()
    .slice(0, 16)
  let filter = ''
  let mine = false
  let chosen: Record<string, string> = {}
  let panel = 'matches'
  $: slug = $route[1] || ''
  $: details = query<EventDetail>('events.get', { id: slug })
  $: current = $details.data
  $: host = current?.owner.id === $me.id
  $: entries = current?.entrants || []
  $: names = new Map(entries.map((p) => [p.user.id, p.user.name]))
  $: matches = [...Array(current?.round || 0)].map(
    (_, i) => current?.tables.filter((t) => t.round === i + 1) || [],
  )
  $: open = current?.status === 'open'
  $: playing = current?.status === 'playing'
  $: ended = current?.status === 'ended'
  $: filtered = ($list.data || []).filter(
    (e) => (!filter || e.status === filter) && (!mine || e.owner.id === $me.id || e.joined),
  )
  async function submit() {
    if (saving) return
    saving = true
    const result = await mutate('events.create', {
      name,
      about,
      venue,
      mode,
      rounds,
      preset,
      onsite,
      club,
      start: new Date(start).getTime(),
    })
    saving = false
    if (result) {
      name = about = venue = club = ''
      go('/events/' + result.id)
    }
  }
  async function change(op: string, args: object = {}, success = '') {
    if (saving) return
    saving = true
    const response = await mutate('events.' + op, { id: slug, ...args }, success)
    if (response && op === 'advance') panel = 'matches'
    saving = false
  }
  async function decide(t: Table) {
    const winner = chosen[t.id]
    if (!winner || !current) return
    if (
      !confirm(
        names.get(winner) + 'さんの' + (current.onsite ? '勝利' : '不戦勝') + 'で確定しますか？',
      )
    )
      return
    await change(current.onsite ? 'result' : 'forfeit', { winner, eventId: slug, tableId: t.id })
  }
  async function share() {
    try {
      await navigator.clipboard.writeText(location.href)
      toast('大会リンクをコピーしました。')
    } catch {
      toast('コピーできません。アドレス欄からリンクをコピーしてください。', true)
    }
  }
  async function download(i: number, user: Identity) {
    if (!current || !ended) return
    try {
      await certificate(
        '賞状',
        user.name,
        ['優勝', '準優勝', '第3位'][i],
        current.name,
        new Date(current.start).toLocaleDateString('ja-JP', { dateStyle: 'long' }),
      )
    } catch (e) {
      toast((e as Error).message, true)
    }
  }
</script>

{#snippet description(e: EventInfo)}
  <div class="row">
    <span class="tag" class:accent={e.status === 'open' || e.status === 'playing'}>
      {status[e.status]}
    </span>
    <small class="muted">{dateText(e.start)}</small>
    {#if e.club}<a href={'#/clubs/' + e.club}>クラブ限定</a>{/if}
  </div>
  <h2><a href={'#/events/' + e.id}>{e.name}</a></h2>
  <div class="row notes">
    <span>{e.onsite ? '対面' + (e.venue ? ' ・ ' + e.venue : '') : 'オンライン'}</span>
    <span>{modes[e.mode]}</span><span>{presets[e.preset]}</span>
    <span>主催　{e.owner.name}</span>
  </div>
{/snippet}

<div class="page">
  <div class="spread">
    <h1>{slug === 'new' ? '大会を作る' : '大会'}</h1>
    {#if slug}
      <a href="#/events">大会一覧へ</a>
    {:else if !$me.guest}
      <a class="button primary" href="#/events/new"><Plus size={20} />大会を作る</a>
    {:else}<a href="#/user/login">ログインして参加</a>{/if}
  </div>
  {#if slug === 'new'}
    {#if $me.guest}<a href="#/user/register">登録して大会を作る</a>
    {:else}
      <form class="page create" on:submit|preventDefault={submit}>
        <label class="field">大会名<input required maxlength="48" bind:value={name} /></label>
        <div class="form-grid">
          <label class="field">
            開催日時<input type="datetime-local" required bind:value={start} />
          </label>
          <label class="field">
            会場<select bind:value={onsite}>
              <option value={false}>オンライン</option><option value={true}>対面</option>
            </select>
          </label>
          {#if onsite}<label class="field">
              会場名<input maxlength="80" required bind:value={venue} />
            </label>{/if}
        </div>
        <div class="form-grid">
          <label class="field">
            対戦形式<select bind:value={mode}>
              {#each Object.entries(modes) as [k, v]}<option value={k}>{v}</option>{/each}
            </select>
          </label>
          <label class="field">
            ルール<select bind:value={preset}>
              {#each Object.entries(presets) as [k, v]}<option value={k}>{v}</option>{/each}
            </select>
          </label>
          {#if mode === 'swiss'}<label class="field">
              回戦数<input type="number" min="1" max="32" required bind:value={rounds} />
            </label>{/if}
          <label class="field">
            参加条件<select bind:value={club}>
              <option value="">すべての登録者</option>{#each $me.clubs as c}<option value={c.id}>
                  {c.name}のメンバーのみ
                </option>{/each}
            </select>
          </label>
        </div>
        <label class="field">
          大会の説明<textarea
            bind:value={about}
            maxlength="1000"
            rows="6"
            placeholder="進行方法や参加者への連絡"></textarea>
        </label>
        <small class="muted">
          公開すると参加登録とチェックインを受け付けます。組み合わせは主催者が大会ページで開始したときに決まります。
        </small>
        <div><button class="primary" disabled={saving}>大会を公開</button></div>
      </form>
    {/if}
  {:else if !slug}
    <div class="row">
      <select bind:value={filter} aria-label="大会の状態">
        <option value="">すべての大会</option>
        {#each Object.entries(status) as [key, value]}<option value={key}>{value}</option>{/each}
      </select>
      {#if !$me.guest}<label class="check">
          <input type="checkbox" bind:checked={mine} />参加・主催した大会
        </label>{/if}
    </div>
    {#each filtered as e}
      <div class="event spread">
        <div class="info">{@render description(e)}</div>
        <div class="row">
          {#if e.joined}<span class="tag">{e.ready ? '受付済み' : '登録済み'}</span>{/if}
          <small class="muted">{e.entries}人</small>
          <a href={'#/events/' + e.id} class="button">{e.status === 'ended' ? '結果' : '詳細'}</a>
        </div>
      </div>
    {:else}
      <p class="empty panel">該当する大会はありません。</p>
    {/each}
  {:else if $details.error}
    <p class="error">{$details.error}</p>
  {:else if current}
    <div class="panel page">
      <div class="spread">
        <div class="info">{@render description(current)}</div>
        <button on:click={share}><Copy size={16} />大会リンク</button>
      </div>
      {#if current.about}<p class="about">{current.about}</p>{/if}
      <div class="spread">
        <b>{current.entries}人登録 ・ {current.checked}人チェックイン</b>
        {#if open}
          <div class="row">
            {#if $me.guest}
              <a href="#/user/login">ログインして参加</a>
            {:else if current.joined}
              <button
                class:primary={!current.ready}
                disabled={saving}
                on:click={() => change('check', { checked: !current?.ready })}
              >
                {current.ready ? 'チェックイン取消' : 'チェックイン'}
              </button>
              <button
                disabled={saving}
                on:click={() =>
                  confirm('参加登録を取り消しますか？') && change('enter', { enter: false })}
              >
                登録を取り消す
              </button>
            {:else}
              <button
                class="primary"
                disabled={saving}
                on:click={() => change('enter', { enter: true })}
              >
                参加登録
              </button>
            {/if}
          </div>
        {:else if current.round}<strong>第{current.round}回戦 / 全{current.rounds}回戦</strong>{/if}
      </div>
    </div>
    {#if host && (open || playing)}
      <div class="stack">
        <h2>主催者メニュー</h2>
        <div class="row">
          <button
            class="primary"
            disabled={saving || !current.canAdvance || current.checked < 2}
            on:click={() =>
              confirm(
                open
                  ? 'チェックイン済みの選手で大会を開始しますか？'
                  : '次の回戦の組み合わせを決めますか？',
              ) && change('advance')}
          >
            {open ? '大会開始' : '次の回戦へ'}
          </button>
          <button
            disabled={saving || !current.entries}
            on:click={() => change('notify', {}, '参加者に通知しました。')}
          >
            参加者を呼び出す
          </button>
          {#if open}<button
              class="danger"
              disabled={saving}
              on:click={() => confirm('大会を中止しますか？') && change('cancel')}
            >
              大会を中止
            </button>{/if}
        </div>
        {#if open}<small class="muted">
            2人以上のチェックイン後に開始できます。未受付の選手は組み合わせに含めません。
          </small>{/if}
      </div>
    {/if}
    {#if current.round}
      <div class="tabs">
        <button class:active={panel === 'matches'} on:click={() => (panel = 'matches')}>
          {current.mode === 'knockout' ? 'トーナメント表' : '組み合わせ'}
        </button>
        <button class:active={panel === 'standings'} on:click={() => (panel = 'standings')}>
          順位表
        </button>
      </div>
      {#if panel === 'matches'}
        <div class:bracket={current.mode === 'knockout'} class="page">
          {#each matches as tables, index}
            <section class="stack">
              <h2>第{index + 1}回戦</h2>
              <div class="matches">
                {#each tables as t}
                  {@const invited = t.players.includes($me.id)}
                  <div class="match stack" class:invited>
                    <small class="muted">
                      {t.players.length === 1 || t.forfeit ? '不戦勝' : '第' + t.table + '卓'}
                    </small>
                    {#each t.players as p}
                      <div class="spread">
                        <span>{names.get(p)}</span>{#if t.winner === p}<b class="accent">勝</b>{/if}
                      </div>
                    {/each}
                    {#if t.room && !t.forfeit}
                      <a
                        class="button"
                        class:primary={invited && !t.winner}
                        href={(t.winner ? '#/replay/' : invited ? '#/room/' : '#/watch/') + t.room}
                      >
                        {t.winner ? '局後検討' : invited ? '卓に入る' : '観戦'}
                      </a>
                    {:else if !t.winner && current.onsite}
                      <a class="button" href={'#/math/live/' + slug + '/' + t.id}>審判・記録</a>
                    {/if}
                    {#if host && playing && !t.winner}
                      <details>
                        <summary>{current.onsite ? '結果入力' : '開始前の不戦勝'}</summary>
                        <div class="stack">
                          <select bind:value={chosen[t.id]} aria-label="勝者">
                            <option value="">勝者を選択</option>
                            {#each t.players as p}<option value={p}>{names.get(p)}</option>{/each}
                          </select>
                          <button disabled={saving || !chosen[t.id]} on:click={() => decide(t)}>
                            結果を確定
                          </button>
                        </div>
                      </details>
                    {/if}
                  </div>
                {/each}
              </div>
            </section>
          {/each}
        </div>
      {/if}
      {#if ended || panel === 'standings'}
        <h2>{ended ? '最終順位' : '現在の順位'}</h2>
        <div class="scroll">
          <table>
            <thead>
              <tr>
                <th>順位</th><th>名前</th><th>勝</th><th>敗</th><th>相手の勝数</th>{#if ended}<th>
                    賞状
                  </th>{/if}
              </tr>
            </thead>
            <tbody>
              {#each current.standings as row, i}
                <tr class:accent={i === 0}>
                  <td>{i + 1}</td><td>{row.user.name}</td><td>{row.wins}</td><td>
                    {row.losses}
                  </td><td>{row.tie}</td>
                  {#if ended}<td>
                      {#if i < 3}<button on:click={() => download(i, row.user)}>
                          <Download size={16} />PDF
                        </button>{/if}
                    </td>{/if}
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
        <small class="muted">勝数が同じ場合は対戦相手の合計勝数、初期抽選順で決めます。</small>
      {/if}
    {:else}
      <h2>参加者</h2>
      {#each entries as entry}
        <div class="spread">
          <a href={'#/user/' + entry.user.handle}>{entry.user.name}</a>
          <div class="row">
            <b class:accent={entry.checked}>{entry.checked ? '受付済み' : '未受付'}</b>
            {#if host && open}
              <button
                disabled={saving}
                on:click={() => change('check', { uid: entry.user.id, checked: !entry.checked })}
              >
                {entry.checked ? '取消' : '受付'}
              </button>
            {/if}
          </div>
        </div>
      {:else}<small class="muted">参加者はまだいません。</small>{/each}
    {/if}
  {/if}
</div>

<style>
  .create {
    max-width: 800px;
  }
  .info {
    display: grid;
    gap: 8px;
  }
  .notes {
    color: var(--muted);
    font-size: var(--sm);
    gap: 4px 16px;
  }
  .event {
    border-bottom: 2px solid var(--line);
    padding-bottom: 24px;
  }
  h2 a {
    color: inherit;
    text-decoration: none;
  }
  h2 a:hover {
    color: var(--accent);
  }
  .about {
    white-space: pre-wrap;
  }
  .row select {
    width: auto;
  }
  .matches {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(248px, 100%), 1fr));
    gap: 16px;
  }
  .match {
    border: 2px solid var(--line);
    border-radius: 8px;
    padding: 16px;
    gap: 8px;
  }
  .invited {
    border-color: var(--accent);
  }
  .bracket {
    flex-direction: row;
    overflow-x: auto;
    padding-bottom: 12px;
  }
  .bracket section {
    min-width: min(284px, 100%);
  }
  .bracket .matches {
    display: flex;
    flex-direction: column;
    justify-content: space-around;
    flex: 1;
  }
  details,
  .match small {
    font-size: var(--sm);
  }
  summary {
    margin-bottom: 8px;
  }
  th {
    white-space: nowrap;
  }
</style>
