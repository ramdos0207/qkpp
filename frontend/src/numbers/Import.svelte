<script lang="ts">
  import { call, me, online, revision, route, go, dateText, toast } from '../app'
  import { draft, saveDraft, download } from './board'
  import SheetReview from './SheetReview.svelte'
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
  type Summary = { moves: number; numbers: [string, string][] }
  let sheet = draft()
  let rows: Sheet[] = []
  let names: Record<string, Summary> | undefined
  let selected = ''
  let error = ''
  let busy = false
  let loaded = ''
  let details: HTMLDetailsElement
  const decisions: Record<string, string> = {
    approved: '承認済み',
    pending: '承認待ち',
    declined: '見送り',
  }
  $: stored = saveDraft(sheet)
  $: if ($online && !$me.guest && $revision > 0) refresh($revision)
  $: active = rows.find((s) => s.id === $route[2])
  async function refresh(_n: number) {
    try {
      rows = await call('math.records')
    } catch {}
  }
  async function preview() {
    busy = true
    names = undefined
    error = ''
    try {
      loaded = sheet.text
      names = await call<Record<string, Summary>>('math.preview', { text: loaded })
      selected = Object.keys(names).find((n) => n === $me.name) || Object.keys(names)[0]
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = false
    }
  }
  async function file(e: Event) {
    const picked = (e.currentTarget as HTMLInputElement).files?.[0]
    if (!picked) return
    if (picked.size > 32768) {
      error = '数譜が大きすぎます。32KB以下のファイルを選んでください。'
      return
    }
    sheet.text = await picked.text()
    sheet.title = picked.name.replace(/\.txt$/i, '')
    if ($online) await preview()
  }
  async function save() {
    if (!names || loaded !== sheet.text) return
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
      await refresh($revision)
      go('/math/import/' + result.id)
      details.open = false
      names = undefined
      sheet = { title: '', text: '', members: {}, offline: false }
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = false
    }
  }
  async function decide(id: string, approve: boolean) {
    busy = true
    try {
      const { count } = await call('math.decide', { id, approve })
      toast(approve ? count + '手を対面の記録として保存しました。' : '記録への追加を見送りました。')
      await refresh($revision)
    } catch (e) {
      toast((e as Error).message, true)
    } finally {
      busy = false
    }
  }
</script>

<div class="stack">
  <details class="panel" bind:this={details} open={!$route[2]}>
    <summary>数譜を取り込む</summary>
    <div class="stack body">
      <div class="form-grid">
        <label class="field">
          対局名（任意）<input
            bind:value={sheet.title}
            maxlength="60"
            placeholder="例　12月の例会"
          />
        </label>
        <label class="field">
          テキストファイル<input type="file" accept=".txt,text/plain" on:change={file} />
        </label>
      </div>
      <label class="field">
        数譜
        <textarea
          rows="6"
          spellcheck="false"
          maxlength="32768"
          class="number"
          bind:value={sheet.text}
          placeholder={'先手:(QK)\n後手:(73)\n先手:QK#'}></textarea>
      </label>
      {#if sheet.text.trim()}
        <SheetReview text={sheet.text} title={sheet.title} />
      {/if}
      <div class="row">
        <label class="check">
          <input type="radio" bind:group={sheet.offline} value={false} />自己申告
        </label>
        <label class="check">
          <input type="radio" bind:group={sheet.offline} value={true} />記録係つきの対面
        </label>
      </div>
      {#if !stored && sheet.text}
        <p class="error" role="alert">
          端末に下書きを保存できません。画面を閉じる前に数譜をファイルに保存してください。
        </p>
        <div><button on:click={() => download(sheet.text, sheet.title)}>数譜を保存</button></div>
      {/if}
      {#if !$online}
        <p class="muted">
          {stored && sheet.text
            ? '入力内容をこの端末に保存しました。'
            : ''}通信が戻ると内容を確認できます。
        </p>
      {:else if !names || sheet.text !== loaded}
        <div>
          <button class="primary" disabled={busy || !sheet.text.trim()} on:click={preview}>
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
                        bind:value={sheet.members[name]}
                      />
                    </td>
                  {/if}
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
        {#if sheet.offline}
          <p>入力したIDの参加者に記録の承認を依頼します。承認後に本人の図鑑に反映されます。</p>
        {:else}
          <label class="field">
            自分の名前<select bind:value={selected}>
              {#each Object.keys(names) as n}<option value={n}>{n}</option>{/each}
            </select>
          </label>
        {/if}
        <small class="muted">レートには影響しません。配札、パス、誤宣言は集計から除きます。</small>
        {#if $me.guest}
          <p><a href="#/user">登録またはログイン</a>すると保存できます。</p>
        {:else}
          <div>
            <button class="primary" disabled={busy} on:click={save}>
              {sheet.offline ? '承認を依頼' : '記録を保存'}
            </button>
          </div>
        {/if}
      {/if}
      {#if error}<p role="alert" class="error">{error}</p>{/if}
    </div>
  </details>
  {#if active}
    <section class="stack">
      <h2>{active.title || '対局の記録'}</h2>
      <small class="muted">{dateText(active.at)}　記録者　{active.recorder}</small>
      <pre class="panel number">{active.text}</pre>
      {#key active.id}<SheetReview text={active.text} title={active.title} />{/key}
      {#if active.offline}
        <div class="row">
          {#each Object.entries(active.decisions) as [name, status]}
            <span class="tag">{name}　{decisions[status]}</span>
          {/each}
        </div>
      {/if}
      <div class="row">
        {#if active.participant && active.decisions[active.participant] === 'pending'}
          <button
            class="primary"
            disabled={busy}
            on:click={() => active && decide(active.id, true)}
          >
            {active.participant} として承認
          </button>
          <button disabled={busy} on:click={() => active && decide(active.id, false)}>
            見送る
          </button>
        {/if}
        <button on:click={() => active && download(active.text, active.title)}>数譜を保存</button>
      </div>
    </section>
  {/if}
  {#if rows.length}
    <h2>保存した記録と承認依頼</h2>
    <table>
      <tbody>
        {#each rows as row}
          <tr>
            <td>
              <a href={'#/math/import/' + row.id}>{row.title || '対局の記録'}</a><br /><small>
                {dateText(row.at)}
              </small>
            </td>
            <td>{row.offline ? '対面' : '自己申告'}</td>
            <td>{row.participant ? decisions[row.decisions[row.participant]] : '記録係'}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
</div>

<style>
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
</style>
