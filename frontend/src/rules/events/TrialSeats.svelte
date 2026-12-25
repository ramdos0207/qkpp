<script lang="ts">
  import { tick } from 'svelte'
  import { call } from '../../app'
  import CodeEditor from '../../editor/CodeEditor.svelte'
  import { offsetAt, type Issue } from '../../editor/diagnostics'
  import { levels } from '../../play/api'
  import type { TrialSeat } from './trial-bots'
  import type { Publication, Revision } from './types'

  interface Props {
    count: number
    seats: TrialSeat[]
    current: string
    original: string
    reference: string
  }

  let {
    count = $bindable(),
    seats = $bindable(),
    current,
    original,
    reference = $bindable(),
  }: Props = $props()

  let dialog = $state<HTMLDialogElement>()!
  let code = $state<CodeEditor>()!
  let editing = $state(false)
  let issues: Issue[] = $state([])
  export async function report(problems: Issue[]) {
    issues = problems
    editing = true
    dialog.showModal()
    await tick()
    code?.focus(offsetAt(reference, problems[0]))
  }
  let file = $state<HTMLInputElement>()!
  let error = $state('')
  let reading = $state(false)
  let origin = $state('')
  type Entry = Pick<Publication, 'id' | 'name' | 'author'> & {
    format: 'bot' | 'toml'
  }
  let entries = $state<Entry[]>()
  let versions: Revision[] = $state([])
  let selected = $state('')
  let version = $state('')
  const active = $derived(seats.slice(0, count))
  const humans = $derived(active.filter((seat) => seat.kind === 'human').length)
  const comparing = $derived(active.some((seat) => seat.kind === 'reference'))

  function assign(humans: number) {
    seats = seats.map((seat, i) => ({ ...seat, kind: i < humans ? 'human' : 'current' }))
  }

  function useSource(code: string, label = '') {
    error = ''
    issues = []
    origin = label
    reference = code
  }

  // Only explicit browsing reads public versions. Do not send the draft,
  // the reference, or the trial results to the server.
  async function browse(action: 'list' | 'versions' | 'load', id = '') {
    reading = true
    error = ''
    try {
      if (action === 'list') {
        selected = ''
        versions = []
        entries = (await call<Entry[]>('rules.list')).filter((item) => item.format === 'bot')
      } else if (action === 'versions') {
        selected = id
        versions = []
        const item = entries?.find((item) => item.id === id)
        // Standalone bots include history only in the detailed response.
        if (item) versions = (await call<Publication>('rules.get', { id })).history
        version = versions[0]?.id ?? ''
      } else {
        const item = await call<Publication & { project: { bot: string } }>('rules.get', {
          id: version,
        })
        const code = item.project.bot
        if (!code.trim()) throw Error('この版には戦略がありません。別の版か作品を選んでください。')
        if (dialog.open) useSource(code, item.name + ' v' + item.version)
      }
    } catch (e) {
      error = (e as Error).message
    } finally {
      reading = false
    }
  }

  async function read() {
    const source = file.files?.[0]
    if (!source) return
    error = ''
    reading = true
    try {
      if (source.size > 512 * 1024) throw Error('512KiB以内のファイルを選んでください。')
      if (!source.name.endsWith('.ts')) throw Error('botの.tsファイルを選んでください。')
      const code = await source.text()
      if (!code.trim()) throw Error('戦略が空です。別のファイルを選んでください。')
      if (dialog.open) useSource(code, source.name)
    } catch (e) {
      error = (e as Error).message
    } finally {
      reading = false
      file.value = ''
    }
  }
</script>

<button
  aria-haspopup="dialog"
  disabled={count < 2 || count > 16 || !Number.isInteger(count)}
  onclick={() => dialog.showModal()}
>
  席とbotを設定
</button>
{#if active.length && humans !== active.length}
  <small>人間{humans}人・bot{active.length - humans}人{comparing ? '（比較用あり）' : ''}</small>
{/if}
<dialog closedby="any" bind:this={dialog} aria-label="試し対局の席とbot">
  <div class="stack">
    <div class="spread">
      <h2>席とbot</h2>
      <button disabled={reading} onclick={() => dialog.close()}>閉じる</button>
    </div>
    <div class="row">
      <button onclick={() => assign(count)}>全席を人間に</button>
      <button onclick={() => assign(1)}>席1以外をbotに</button>
      <button onclick={() => assign(0)}>全席をbotに</button>
      <button
        onclick={() => {
          count = 2
          assign(0)
          seats[1] = { kind: 'reference', level: seats[0].level }
        }}
      >
        2人で新旧を比較
      </button>
    </div>
    <div class="stack seats">
      {#each active as seat, i}
        <div class="row">
          <strong>席{i + 1}</strong>
          <select aria-label={'席' + (i + 1) + 'の担当'} bind:value={seats[i].kind}>
            <option value="human">人間</option>
            <option value="current">{current ? '編集中のbot' : '汎用bot'}</option>
            <option value="reference">比較用bot</option>
          </select>
          {#if seat.kind !== 'human'}
            <select
              class="strength"
              aria-label={'席' + (i + 1) + 'の強さ'}
              bind:value={seats[i].level}
            >
              {#each levels.slice(1) as level, j}
                <option value={j + 1}>{level}</option>
              {/each}
            </select>
          {/if}
        </div>
      {/each}
    </div>
    <small>全席をbotにすると連戦もできます。</small>
    <hr />
    <strong>比較用bot</strong>
    <small>
      {origin
        ? origin + ' の戦略です。'
        : reference
          ? reference === original
            ? '開いたときの戦略です。'
            : 'この画面で控えた戦略です。'
          : '戦略を指定してください。'}
    </small>
    {#if comparing && reference && reference === current}
      <small class="warning">
        編集中のbotと同じコードです。戦略の違いを比べるには、どちらかを変更してください。
      </small>
    {/if}
    <fieldset class="stack" disabled={reading}>
      <div class="row">
        <button disabled={!current} onclick={() => useSource(current)}> 今の戦略を控える </button>
        <button disabled={!original} onclick={() => useSource(original)}> 元の戦略を使う </button>
        <button onclick={() => file.click()}>ファイルから読み込む</button>
        <button onclick={() => browse('list')}>
          {entries ? '公開一覧を更新' : '公開作品から選ぶ'}
        </button>
        <input
          hidden
          type="file"
          accept=".ts"
          aria-label="比較用botのファイル"
          bind:this={file}
          onchange={read}
        />
      </div>
      {#if entries?.length}
        <select
          aria-label="比較する公開作品"
          value={selected}
          onchange={(e) => browse('versions', e.currentTarget.value)}
        >
          <option value="">公開作品を選択</option>
          {#each entries as item}
            <option value={item.id}>
              {item.name}（{item.author}）
            </option>
          {/each}
        </select>
        {#if versions.length}
          <div class="row">
            <select aria-label="比較する版" bind:value={version}>
              {#each versions as revision}
                <option value={revision.id}>v{revision.version}　{revision.summary}</option>
              {/each}
            </select>
            <button onclick={() => browse('load')}>この版の戦略を使う</button>
          </div>
        {/if}
      {:else if entries}
        <small>公開作品がありません。</small>
      {/if}
      <details bind:open={editing}>
        <summary>コードを確認・貼り付け</summary>
        {#if editing}
          <CodeEditor
            bind:this={code}
            label="比較用botのコード"
            language="bot"
            file="bot"
            {issues}
            bind:value={reference}
            oninput={() => {
              origin = ''
              error = ''
              issues = []
            }}
            rows={8}
          />
        {/if}
      </details>
    </fieldset>
    {#if reading}<small role="status">読み込んでいます。</small>{/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <button class="primary" disabled={reading} onclick={() => dialog.close()}>設定を終える</button>
  </div>
</dialog>

<style>
  .seats {
    gap: 8px;
  }
  .row select {
    flex: 1 1 9em;
  }
  select.strength {
    flex: 1 1 6em;
    max-width: 7em;
  }
  details :global(.code-editor) {
    margin-top: 8px;
  }
  @media (max-width: 767px) {
    dialog {
      padding: 16px;
    }
    .seats .row {
      display: grid;
      grid-template-columns: 2.5em minmax(0, 1fr);
    }
    .strength {
      grid-column: 2;
    }
  }
</style>
