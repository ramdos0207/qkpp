<script lang="ts">
  import { tick } from 'svelte'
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
  let selected = ''
  let error = ''
  let busy = false
  let loaded = ''
  let details: HTMLDetailsElement
  let input: HTMLTextAreaElement
  let lineInput: HTMLInputElement
  let line = 0
  let replacement = ''
  let before: { original: string; edited: string; line: number } | undefined
  $: issue = Number(error.match(/^(\d+)行目/)?.[1]) || 0
  async function correct(n: number) {
    const row = sheet.text.split('\n')[n - 1]
    if (row === undefined || busy) return
    replacement = row
    line = n
    await tick()
    lineInput?.focus()
    lineInput?.select()
  }
  function applyLine() {
    if (!line || !replacement.trim()) return
    const rows = sheet.text.split('\n')
    const original = sheet.text
    rows[line - 1] = replacement
    const edited = rows.join('\n')
    if (original !== edited) {
      before = { original, edited, line }
      sheet.text = edited
      resetPreview()
    }
    line = 0
  }
  function undoLine() {
    if (before?.edited !== sheet.text) return
    sheet.text = before.original
    before = undefined
    resetPreview()
  }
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
    before = undefined
    line = 0
    names = undefined
    loaded = selected = error = ''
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
      const people = Object.keys(names)
      selected = people.length === 1 ? people[0] : (people.find((n) => n === $me.name) ?? '')
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = false
    }
  }
  function load(next: Draft) {
    if (!replaceable(sheet, next)) return false
    sheet = next
    before = undefined
    line = 0
    resetPreview()
    return true
  }
  function resetPreview() {
    loaded = selected = error = ''
    names = undefined
    details.open = true
  }
  function open(next: Draft) {
    if (load(next)) input.focus()
  }
  function clear(keep: boolean) {
    if (
      keep ? !keepCopy(sheet) : !confirm('入力中の数譜を消しますか？別に保存した控えは残ります。')
    )
      return
    sheet = { title: '', text: '', members: {}, offline: sheet.offline }
    before = undefined
    line = 0
    resetPreview()
    input.focus()
  }
  async function file(e: Event) {
    const control = e.currentTarget as HTMLInputElement
    const picked = control.files?.[0]
    control.value = ''
    if (!picked) return
    if (picked.size > 32768) {
      error = '数譜が大きすぎます。32KB以下のファイルを選んでください。'
      return
    }
    busy = true
    try {
      const next = {
        ...sheet,
        text: await picked.text(),
        title: picked.name.replace(/\.txt$/i, '').slice(0, 60),
        members: {},
      }
      if (load(next) && $online) await preview()
    } catch {
      error = 'ファイルを開けません。テキスト形式で保存し直してください。'
    } finally {
      busy = false
    }
  }
  async function save() {
    if (!names || loaded !== sheet.text || (sheet.offline ? !recipients.count : !selected)) return
    busy = true
    error = ''
    try {
      const members = Object.fromEntries(
        Object.keys(names).map((name) => [name, sheet.members[name] || '']),
      )
      const result = await call(sheet.offline ? 'math.record' : 'math.import', {
        title: sheet.title,
        text: loaded,
        name: selected,
        members,
      })
      if (sheet.offline) attachRecord(loaded, result.id)
      requests = false
      await refresh($revision, result.id, false, true)
      go('/math/import/' + result.id)
      details.open = false
      names = undefined
      sheet = { title: '', text: '', members: {}, offline: false }
      before = undefined
      line = 0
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
  <SheetLibrary current={sheet} {open} {busy} records={rows} />
  {#if owner !== 'guest' && shared.text.trim() && !sameSheet(shared, sheet)}
    <div>
      <button class="link" disabled={busy} on:click={() => open(structuredClone(shared))}>
        ゲストが入力中の数譜を読み込む
      </button>
    </div>
  {/if}
  <details class="panel" bind:this={details} open={!$route[2]}>
    <summary>数譜を取り込む</summary>
    <div class="stack body">
      <SheetGuide />
      <div class="form-grid">
        <label class="field">
          対局名（任意）<input
            bind:value={sheet.title}
            disabled={busy}
            maxlength="60"
            placeholder="例　12月の例会"
          />
        </label>
        <label class="field">
          テキストファイル<input
            type="file"
            disabled={busy}
            accept=".txt,text/plain"
            on:change={file}
          />
        </label>
      </div>
      <label class="field">
        数譜
        <textarea
          rows="6"
          spellcheck="false"
          maxlength="32768"
          class="number"
          disabled={busy}
          bind:this={input}
          bind:value={sheet.text}
          on:input={() => {
            line = 0
            before = undefined
            error = ''
          }}
          placeholder={'先手:(QK)\n後手:(73)\n先手:QK#'}></textarea>
      </label>
      {#if line}
        <form class="stack correction" on:submit|preventDefault={applyLine}>
          <label class="field">
            {line}行目の内容
            <input
              class="number"
              spellcheck="false"
              bind:this={lineInput}
              bind:value={replacement}
              disabled={busy}
            />
          </label>
          <div class="row">
            <button type="submit" disabled={busy || !replacement.trim()}>この行を更新</button>
            <button type="button" on:click={() => (line = 0)}>やめる</button>
          </div>
        </form>
      {:else if before?.edited === sheet.text}
        <div>
          <button class="link" disabled={busy} on:click={undoLine}>
            {before.line}行目の変更を戻す
          </button>
        </div>
      {/if}
      {#if sheet.text.trim()}
        <SheetReview
          text={sheet.text}
          title={sheet.title}
          source={sheet}
          {correct}
          path="/math/import"
        />
      {/if}
      <div class="row">
        <label class="check">
          <input type="radio" disabled={busy} bind:group={sheet.offline} value={false} />自己申告
        </label>
        <label class="check">
          <input
            type="radio"
            disabled={busy}
            bind:group={sheet.offline}
            value={true}
          />記録係つきの対面
        </label>
      </div>
      {#if !stored && sheet.text}
        <p class="error" role="alert">
          端末に下書きを保存できません。画面を閉じる前に数譜をファイルに保存してください。
        </p>
      {/if}
      {#if !$online}
        <p class="muted">
          {stored && sheet.text
            ? '入力内容をこの端末に保存しました。'
            : ''}通信が戻ると内容を確認できます。
        </p>
      {:else if !names || sheet.text !== loaded}
        <div>
          <button
            class="primary"
            disabled={busy || !!line || !sheet.text.trim()}
            on:click={preview}
          >
            内容を確認
          </button>
        </div>
      {:else}
        <div class="scroll">
          <table>
            <thead>
              <tr>
                <th>対局者</th><th>行数</th><th>記録対象</th>{#if sheet.offline}<th>
                    参加者ID
                  </th>{/if}
              </tr>
            </thead>
            <tbody>
              {#each Object.entries(names) as [name, stats]}
                <tr>
                  <td>{name}</td><td>{stats.moves}</td><td>{stats.numbers.length}手</td>
                  {#if sheet.offline}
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
                  {/if}
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
        {#if sheet.offline}
          {#if recipients.error}
            <p role="alert" class="error">{recipients.error}</p>
          {:else if recipients.count}
            <p>
              入力した{recipients.count}人に数譜全体を共有します。承認後に本人の図鑑に反映されます。
            </p>
          {:else}
            <p>承認を依頼する参加者のIDを1人以上入力してください。空欄の人には送りません。</p>
          {/if}
        {:else}
          <label class="field">
            自分の名前<select aria-label="自分の名前" bind:value={selected} disabled={busy}>
              <option disabled value="">数譜の中から選んでください</option>
              {#each Object.keys(names) as n}<option value={n}>{n}</option>{/each}
            </select>
          </label>
          {#if selected}
            <SheetParty name={selected} text={loaded} preview={names[selected]} />
          {/if}
        {/if}
        <small class="muted">レートには影響しません。配札、パス、誤宣言は集計から除きます。</small>
        {#if $me.guest}
          <p><a href="#/user">登録またはログイン</a>すると保存できます。</p>
        {:else if saved}
          <p>同じ数譜を保存済みです。<a href={'#/math/import/' + saved.id}>登録した記録へ</a></p>
        {:else}
          <div>
            <button
              class="primary"
              disabled={busy || !!line || (sheet.offline ? !recipients.count : !selected)}
              on:click={save}
            >
              {sheet.offline ? '承認を依頼' : '記録を保存'}
            </button>
          </div>
        {/if}
      {/if}
      {#if error}<p role="alert" class="error">{error}</p>{/if}
      {#if issue && !line}<div>
          <button class="link" on:click={() => correct(issue)}>{issue}行目を編集</button>
        </div>{/if}
      {#if sheet.text.trim()}
        <details open={!stored || !$online}>
          <summary>この端末に控えを残す</summary>
          <div class="stack body">
            <small>
              対局名・数譜・参加者IDをまとめてこのブラウザに保存します。{$me.guest
                ? 'ゲストの控えは同じ端末の人も開けます。'
                : ''}
            </small>
            <div class="row">
              <button disabled={busy} on:click={() => keepCopy(sheet)}>控えを保存</button>
              <button disabled={busy} on:click={() => clear(true)}>控えを残して新規</button>
              <button disabled={busy} on:click={() => download(sheet.text, sheet.title)}>
                数譜を保存
              </button>
              <button class="link" disabled={busy} on:click={() => clear(false)}>入力を消す</button>
            </div>
          </div>
        </details>
      {/if}
    </div>
  </details>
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
          path={'/math/import/' + encodeURIComponent(active.id)}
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
      {#if nextRequest}<a href={'#/math/import/' + nextRequest.id}>次の承認依頼を開く</a>{/if}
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
                  href={'#/math/import/' + row.id}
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
  .correction {
    gap: 8px;
  }
  .correction input {
    min-width: 0;
    width: 100%;
  }
  .body {
    padding-top: 16px;
  }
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
