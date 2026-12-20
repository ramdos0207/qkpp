<script lang="ts">
  import { call, me, online, revision, route, go, dateText, toast } from '../app'
  import { draft, saveDraft, download, type Sheet as Draft } from './board'
  import SheetReview from './SheetReview.svelte'
  import SheetLibrary from './SheetLibrary.svelte'
  import SheetGuide from './SheetGuide.svelte'
  import SheetParty, { type Summary } from './SheetParty.svelte'
  import { keepCopy, ownerOf, sameSheet, replaceable } from './sheet-shelf'
  import { attachRecord, tablePath } from './sheet-navigation'
  type Sheet = {
    id: string
    title: string
    text: string
    recorder: string
    decisions: Record<string, string>
    at: number
    offline: boolean
    mine: boolean
    participant: string | null
  }
  let owner = ownerOf($me)
  let sheet = draft(owner)
  let shared = draft('guest')
  let rows: Sheet[] = []
  let inbox: Sheet[] = []
  let linked: Sheet | undefined
  let listing = false
  let listError = ''
  let requests = false
  let sequence = 0
  let recentAt = -1
  let inboxAt = -1
  let names: Record<string, Summary> | undefined
  let error = ''
  let busy = false
  let loaded = ''
  const decisions: Record<string, string> = {
    approved: '承認済み',
    pending: '承認待ち',
    declined: '見送り',
  }
  // Initial offline boot can gain an identity without a remount. Leave
  // unfinished guest work in its own slot and offer to resume it explicitly.
  $: if (owner !== ownerOf($me)) {
    owner = ownerOf($me)
    shared = draft('guest')
    sheet = draft(owner)
    names = undefined
    loaded = error = ''
  }
  $: stored = saveDraft(sheet, owner)
  $: requested = $route[2] || ''
  $: connected = $online && !$me.guest
  $: if (connected && $revision > 0) refresh($revision, requested, requests)
  $: active =
    rows.find((s) => s.id === requested) ?? (linked?.id === requested ? linked : undefined)
  $: listingRows = requests ? inbox : rows
  $: nextRequest = requests && after(inbox, requested)
  $: back = active ? tablePath(active.text, active.id) : tablePath(sheet.text)
  $: saved = rows.find((s) => s.mine && s.text === sheet.text && s.offline === sheet.offline)
  $: recipients = checkIds(sheet.members, $me.handle)
  function after(queue: Sheet[], id: string) {
    const next = queue[queue.findIndex((s) => s.id === id) + 1] ?? queue[0]
    return next?.id !== id ? next : undefined
  }
  function checkIds(members: Record<string, string>, own: string) {
    const byId = new Map<string, string>()
    for (const [name, raw] of Object.entries(members)) {
      if (typeof raw !== 'string') continue
      const id = raw.trim().replace(/^@+/, '').toLowerCase()
      if (!id) continue
      if (byId.has(id))
        return {
          error: byId.get(id) + ' と ' + name + ' のIDが重複しています。',
          count: 0,
          addMe: false,
        }
      byId.set(id, name)
    }
    return { count: byId.size, addMe: !!own && !byId.has(own.toLowerCase()), error: '' }
  }
  async function refresh(version: number, id: string, pending: boolean, force = false) {
    const query = ++sequence
    if (force) inboxAt = recentAt = -1
    listing = true
    listError = ''
    try {
      // Reuse the list while moving between records. A direct link from the
      // book or a notice can point further back than the latest 50 sheets.
      if (recentAt !== version) {
        const recent = await call<Sheet[]>('math.records')
        if (query !== sequence) return
        rows = recent
        recentAt = version
      }
      if (pending && inboxAt !== version) {
        const waiting =
          rows.length === 50
            ? await call<Sheet[]>('math.inbox')
            : rows.filter((s) => s.participant && s.decisions[s.participant] === 'pending')
        if (query !== sequence) return
        inbox = waiting
        inboxAt = version
      }
      if (id && !rows.some((s) => s.id === id)) {
        const entry =
          (pending && inbox.find((s) => s.id === id)) ||
          (await call<Sheet[]>('math.records', { id })).find((s) => s.id === id)
        if (query !== sequence) return
        linked = entry
      } else linked = undefined
    } catch (e) {
      if (query === sequence) listError = (e as Error).message
    } finally {
      if (query === sequence) listing = false
    }
  }
  async function preview() {
    busy = true
    names = undefined
    error = ''
    try {
      loaded = sheet.text
      names = await call<Record<string, Summary>>('math.preview', { text: loaded })
      sheet.members = Object.fromEntries(
        Object.keys(names).map((name) => [
          name,
          Object.hasOwn(sheet.members, name) ? sheet.members[name] : '',
        ]),
      )
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = false
    }
  }
  function open(next: Draft) {
    if (!replaceable(sheet, next)) return
    sheet = next
    names = undefined
    loaded = error = ''
    if (requested) go('/math/records')
  }
  function clear() {
    if (!confirm('この数譜の下書きを削除しますか？別に保存した控えは残ります。')) return
    sheet = { title: '', text: '', members: {}, offline: true }
    names = undefined
    loaded = error = ''
  }
  async function save() {
    if (!names || loaded !== sheet.text || !recipients.count) return
    busy = true
    error = ''
    try {
      const members = Object.fromEntries(
        Object.keys(names).map((name) => [name, sheet.members[name] || '']),
      )
      const result = await call('math.record', {
        title: sheet.title,
        text: loaded,
        members,
      })
      attachRecord(loaded, result.id)
      requests = false
      await refresh($revision, result.id, false, true)
      go('/math/records/' + result.id)
      names = undefined
      sheet = { title: '', text: '', members: {}, offline: true }
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = false
    }
  }
  async function decide(id: string, approve: boolean) {
    if (!approve && !confirm('記録への追加を見送りますか？後から承認できなくなります。')) return
    busy = true
    try {
      const { count } = await call('math.decide', { id, approve })
      toast(approve ? count + '手を対面の記録として保存しました。' : '記録への追加を見送りました。')
      await refresh($revision, id, requests, true)
    } catch (e) {
      toast((e as Error).message, true)
    } finally {
      busy = false
    }
  }
</script>

<div class="stack">
  {#if back}<div><a href={'#' + back}>記録した卓に戻る</a></div>{/if}
  <h2>対面の記録と承認依頼</h2>
  <SheetLibrary current={sheet} {open} {busy} records={rows} />
  {#if owner !== 'guest' && shared.text.trim() && !sameSheet(shared, sheet)}
    <div>
      <button class="link" disabled={busy} on:click={() => open(structuredClone(shared))}>
        ゲストの記録を開く
      </button>
    </div>
  {/if}
  {#if !requested}
    <SheetGuide />
  {/if}
  {#if !requested && sheet.text.trim()}
    <section class="stack">
      <h3>{sheet.title || '対局の記録'}</h3>
      <pre class="panel number">{sheet.text}</pre>
      <SheetReview text={sheet.text} title={sheet.title} source={sheet} path="/math/records" />
      <div class="row">
        <button disabled={busy} on:click={() => download(sheet.text, sheet.title)}>
          数譜を保存
        </button>
        <button disabled={busy} on:click={() => keepCopy(sheet)}>控えを保存</button>
        <button class="link" disabled={busy} on:click={clear}>下書きを削除</button>
      </div>
      {#if !stored}
        <p class="error" role="alert">
          端末に下書きを保存できません。画面を閉じる前に数譜をファイルに保存してください。
        </p>
      {/if}
      {#if sheet.offline}
        {#if !$online}
          <p class="muted">
            {stored ? '記録をこの端末に保存しました。' : ''}通信が戻ると内容を確認できます。
          </p>
        {:else if !names || sheet.text !== loaded}
          <div>
            <button class="primary" disabled={busy} on:click={preview}>内容を確認</button>
          </div>
        {:else}
          <div class="scroll">
            <table>
              <thead>
                <tr>
                  <th>対局者</th><th>行数</th><th>記録対象</th><th>参加者ID</th>
                </tr>
              </thead>
              <tbody>
                {#each Object.entries(names) as [name, stats]}
                  <tr>
                    <td>{name}</td><td>{stats.moves}</td><td>{stats.numbers.length}手</td>
                    <td>
                      <input
                        aria-label={name + ' のID'}
                        placeholder="ID"
                        maxlength="64"
                        disabled={busy}
                        bind:value={sheet.members[name]}
                      />
                      {#if recipients.addMe && !sheet.members[name]}
                        <button
                          class="link mine"
                          disabled={busy}
                          aria-label={name + ' に自分のIDを入れる'}
                          on:click={() => (sheet.members[name] = $me.handle)}
                        >
                          自分のIDを入れる
                        </button>
                      {/if}
                    </td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
          {#if recipients.error}
            <p role="alert" class="error">{recipients.error}</p>
          {:else if recipients.count}
            <p>
              入力した{recipients.count}人に数譜全体を共有します。承認後に本人の図鑑に反映されます。
            </p>
          {:else}
            <p>承認を依頼する参加者のIDを1人以上入力してください。空欄の人には送りません。</p>
          {/if}
          <small class="muted">
            レートには影響しません。配札、パス、誤宣言は集計から除きます。
          </small>
          {#if $me.guest}
            <p><a href="#/user">登録またはログイン</a>すると保存できます。</p>
          {:else if saved}
            <p>同じ数譜を保存済みです。<a href={'#/math/records/' + saved.id}>登録した記録へ</a></p>
          {:else}
            <div>
              <button class="primary" disabled={busy || !recipients.count} on:click={save}>
                承認を依頼
              </button>
            </div>
          {/if}
        {/if}
        {#if error}<p role="alert" class="error">{error}</p>{/if}
      {/if}
    </section>
  {:else if !requested && !listing && !rows.length && !listError}
    <p class="muted">対局支援で記録した数譜や、この端末の控えを確認できます。</p>
  {/if}
  {#if listError}
    <div class="stack">
      <p class="error" role="alert">{listError}</p>
      <div>
        <button
          disabled={!connected || listing}
          on:click={() => refresh($revision, requested, requests, true)}
        >
          記録を再読み込み
        </button>
      </div>
    </div>
  {/if}
  {#if active}
    <section class="stack">
      <h2>{active.title || '対局の記録'}</h2>
      <small class="muted">{dateText(active.at)}　記録者　{active.recorder}</small>
      <pre class="panel number">{active.text}</pre>
      {#key active.id}<SheetReview
          text={active.text}
          title={active.title}
          participant={active.participant}
          path={'/math/records/' + encodeURIComponent(active.id)}
        />{/key}
      {#if active.offline}
        <div class="row">
          {#each Object.entries(active.decisions) as [name, status]}
            <span class="tag">{name}　{decisions[status]}</span>
          {/each}
        </div>
      {/if}
      {#if active.participant && active.decisions[active.participant] !== 'declined'}
        {#key active.id}
          <SheetParty name={active.participant} text={active.text} />
        {/key}
        {#if active.decisions[active.participant] === 'pending'}
          <small>
            承認すると「{active.participant}」の手だけが対面の記録として自分の図鑑に加わります。レートには影響しません。
          </small>
          {#if !$online}<p>再接続後に承認できます。</p>{/if}
        {/if}
      {/if}
      <div class="row">
        {#if active.participant && active.decisions[active.participant] === 'pending'}
          <button
            class="primary"
            disabled={busy || !$online}
            on:click={() => active && decide(active.id, true)}
          >
            {active.participant} として承認
          </button>
          <button disabled={busy || !$online} on:click={() => active && decide(active.id, false)}>
            見送る
          </button>
        {/if}
        <button on:click={() => active && download(active.text, active.title)}>数譜を保存</button>
      </div>
      {#if nextRequest}<a href={'#/math/records/' + nextRequest.id}>次の承認依頼を開く</a>{/if}
    </section>
  {:else if requested && !listError}
    {#if !$online}
      <p>再接続後に保存済みの記録を開きます。</p>
    {:else if $me.guest}
      <p>記録係か参加者のアカウントで<a href="#/user">ログイン</a>してください。</p>
    {:else if listing || !$revision}
      <p role="status">記録を読み込んでいます…</p>
    {:else}
      <p role="status">
        記録が見つからないか、閲覧できません。参加したアカウントを確認してください。
      </p>
    {/if}
  {/if}
  {#if rows.length}
    <div class="spread">
      <h2>保存した記録と承認依頼</h2>
      <label class="check">
        <input
          type="checkbox"
          disabled={!connected || busy}
          bind:checked={requests}
        />自分の承認待ちだけ
      </label>
    </div>
    {#if !listingRows.length}
      {#if listing}<p role="status">確認しています…</p>
      {:else if !listError}<p>自分宛ての承認依頼はありません。</p>{/if}
    {:else}
      {#if listingRows.length === 50}<small class="muted">最新の50件を表示しています。</small>{/if}
      <table>
        <tbody>
          {#each listingRows as row}
            <tr>
              <td>
                <a
                  href={'#/math/records/' + row.id}
                  aria-current={requested === row.id ? 'page' : undefined}
                >
                  {row.title || '対局の記録'}
                </a><br /><small>
                  {dateText(row.at)}
                </small>
              </td>
              <td>{row.offline ? '対面' : '自己申告'}</td>
              <td>
                {#if row.participant}
                  <span class:accent={row.decisions[row.participant] === 'pending'}>
                    {decisions[row.decisions[row.participant]]}
                  </span>
                  {#if row.offline}<br /><small>{row.participant}</small>{/if}
                {:else}
                  {@const states = Object.values(row.decisions)}
                  記録係<br /><small>
                    承認 {states.filter((s) => s === 'approved').length}/{states.length}
                  </small>
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  {/if}
</div>

<style>
  pre {
    font: inherit;
    white-space: pre-wrap;
    max-height: 360px;
    overflow: auto;
  }
  td input {
    min-width: 96px;
  }
  .mine {
    margin-top: 8px;
    font-size: var(--sm);
  }
</style>
