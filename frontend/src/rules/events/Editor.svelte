<script lang="ts">
  import { onDestroy } from 'svelte'
  import { call, go, me, remember, cached, toast } from '../../app'
  import Board from './Board.svelte'
  import type { EventView, Form } from './types'

  type Project = { toml: string; sources: Record<string, string> }
  const files = import.meta.glob<string>('../../../../docs/examples/*/*.{toml,ts}', {
    eager: true,
    query: '?raw',
    import: 'default',
  })
  function example(id: string): Project {
    const sources: Record<string, string> = {}
    let toml = ''
    for (const [path, source] of Object.entries(files)) {
      if (!path.includes('/' + id + '/')) continue
      const name = path.split('/').pop()!
      if (name === 'preset.toml') toml = source
      else sources[name.slice(0, -3)] = source
    }
    return { toml, sources }
  }
  let template = 'prime',
    project = example(template),
    file = '',
    newFile = ''
  let count = 3,
    seed = 57,
    seconds = 60,
    access = 'private'
  let view: EventView | undefined,
    viewer = -2
  let busy = false,
    error = '',
    worker: Worker | undefined,
    timer = 0
  let slot = 'event-project.' + $me.id
  let draft = cached<Project | null>(slot, null)
  function load(id: string) {
    project = id === 'draft' && draft ? structuredClone(draft) : example(id)
    file = ''
    error = ''
    template = id
  }
  function add() {
    if (!/^[A-Za-z_]\w*$/.test(newFile) || Object.hasOwn(project.sources, newFile)) {
      error = '未使用の配置IDを英数字と下線で入力してください。'
      return
    }
    file = newFile
    project.sources[file] =
      'export function onPlay(): void {\n  // このルールで判定しないときは return\n}\n'
    project.toml += '\n[[rules]]\nid = "' + file + '"\nrule = "' + file + '"\nversion = "v1"\n'
    newFile = ''
    error = ''
  }
  function save() {
    if (remember(slot, project)) {
      draft = structuredClone(project)
      toast('この端末に保存しました。')
    } else error = '保存できませんでした。ファイルに書き出してください。'
  }
  function download(name: string, data: string) {
    const url = URL.createObjectURL(new Blob([data], { type: 'text/plain' }))
    const link = document.createElement('a')
    link.href = url
    link.download = name
    link.click()
    setTimeout(() => URL.revokeObjectURL(url), 1000)
  }
  async function read(list: FileList | null) {
    if (!list) return
    try {
      const next = structuredClone(project)
      for (const f of Array.from(list)) {
        if (f.size > 131072) throw Error('1ファイル128KiB以内にしてください。')
        if (f.name.endsWith('.toml')) next.toml = await f.text()
        else if (/^[A-Za-z_]\w*\.ts$/.test(f.name))
          next.sources[f.name.slice(0, -3)] = await f.text()
        else throw Error('TOMLか配置IDと同名の .ts を選んでください。')
      }
      project = next
      file = ''
      error = ''
    } catch (e) {
      error = (e as Error).message
    }
  }
  function stop() {
    worker?.terminate()
    worker = undefined
    clearTimeout(timer)
  }
  onDestroy(stop)
  async function run(op: string, input?: Form) {
    if (busy) return
    busy = true
    error = ''
    try {
      const build = op === 'start' || op === 'build'
      if (build) {
        stop()
        worker = new Worker(new URL('./events.worker.ts', import.meta.url), { type: 'module' })
        viewer = -2
      }
      const result = await new Promise<any>((resolve, reject) => {
        timer = window.setTimeout(() => {
          stop()
          view = undefined
          reject(Error('実行時間を超えました。ルールを確認してください。'))
        }, 20000)
        worker!.onerror = () =>
          reject(Error('コンパイラを起動できません。再読み込みしてください。'))
        worker!.onmessage = ({ data }) =>
          data.error ? reject(Error(data.error)) : resolve(data.result)
        worker!.postMessage({
          op: op === 'build' ? op : 'events.' + op,
          project: build ? project : undefined,
          players: count,
          seed,
          viewer,
          input,
          revision: view?.revision,
        })
      })
      if (op === 'build') {
        const room = await call<{ id: string }>('play.create', {
          eventBundle: result,
          access,
          clock: { mode: seconds ? 'perTurn' : 'none', seconds, increment: 0 },
        })
        go('/room/' + room.id)
      } else view = result
    } catch (e) {
      error = (e as Error).message
    } finally {
      clearTimeout(timer)
      busy = false
    }
  }
</script>

<div class="page stack">
  <div class="spread">
    <h1>{view ? view.name : 'TOMLプリセット'}</h1>
    {#if view}<button
        on:click={() => {
          stop()
          view = undefined
          busy = false
          error = ''
        }}
      >
        編集に戻る
      </button>
    {:else}<a href="#/rules">名前付きルール</a>{/if}
  </div>
  {#if error}<pre role="alert" class="error">{error}</pre>{/if}
  {#if view}
    <div class="row">
      <label>
        視点 <select
          bind:value={viewer}
          disabled={busy}
          on:change={() => queueMicrotask(() => run('view'))}
        >
          <option value={-2}>手番に合わせる</option><option value={-1}>観戦</option>
          {#each view.names as name, i}<option value={i}>{name}</option>{/each}
        </select>
      </label>
      <button disabled={busy || !view.undo} on:click={() => run('undo')}>1手戻す</button>
      <button disabled={busy || !view.redo} on:click={() => run('redo')}>1手進める</button>
      {#if !view.ranks.length}
        <button disabled={busy} on:click={() => run('timeout')}>時間切れ</button>
        <button disabled={busy} on:click={() => run('leave')}>手番の人が退出</button>
      {:else if !view.seriesFinished}
        <button
          disabled={busy}
          on:click={() => {
            seed++
            run('next')
          }}
        >
          次の局へ
        </button>
      {/if}
    </div>
    {#key view.revision + '-' + viewer}
      <Board
        {view}
        {busy}
        seat={viewer === -2 ? view.turn : viewer}
        preview={(form) => run('view', form)}
        act={(input) => run('act', input)}
      />
    {/key}
  {:else}
    <div class="row">
      <label>
        お手本 <select value={template} on:change={(e) => load(e.currentTarget.value)}>
          <option value="prime">素数大富豪</option><option value="doubt">ダウト</option>
          {#if draft}<option value="draft">この端末の下書き</option>{/if}
        </select>
      </label>
      <button on:click={save}>下書き保存</button>
      <button
        on:click={() =>
          download(
            file ? file + '.ts' : 'preset.toml',
            file ? project.sources[file] : project.toml,
          )}
      >
        このファイルを書き出す
      </button>
    </div>
    <div class="row">
      <label>
        編集するファイル <select bind:value={file}>
          <option value="">preset.toml</option>
          {#each Object.keys(project.sources) as f}<option value={f}>{f}.ts</option>{/each}
        </select>
      </label>
      <input aria-label="新しい配置ID" placeholder="新しい配置ID" bind:value={newFile} />
      <button on:click={add}>ルールを追加</button>
    </div>
    {#key file}
      {#if file}<textarea
          aria-label="AssemblyScript"
          spellcheck="false"
          bind:value={project.sources[file]}></textarea>
      {:else}<textarea aria-label="プリセットのTOML" spellcheck="false" bind:value={project.toml}
        ></textarea>{/if}
    {/key}
    <div class="row">
      <label>人数 <input type="number" min="2" max="16" bind:value={count} /></label>
      <label>配札番号 <input type="number" min="0" bind:value={seed} /></label>
      <button
        class="primary"
        disabled={busy || !(count >= 2 && count <= 16)}
        on:click={() => run('start')}
      >
        {busy ? 'ビルド中…' : '試し対局を始める'}
      </button>
    </div>
    <details>
      <summary>オンラインで遊ぶ</summary>
      <div class="row">
        <label>
          公開範囲 <select bind:value={access}>
            <option value="private">招待制</option><option value="public">公開</option>
          </select>
        </label>
        <label>
          手番の秒数（0で無制限） <input type="number" min="0" max="86400" bind:value={seconds} />
        </label>
        <button disabled={busy} on:click={() => run('build')}>部屋を作る</button>
      </div>
    </details>
    <details>
      <summary>ファイルを読み込む</summary>
      <label class="field">
        TOMLと配置IDに対応する .ts を選択<input
          type="file"
          accept=".ts,.toml"
          multiple
          on:change={(e) => read(e.currentTarget.files)}
        />
      </label>
    </details>
  {/if}
</div>

<style>
  textarea {
    font-family: monospace;
    font-size: var(--sm);
    line-height: 1.4;
    width: 100%;
    height: clamp(16rem, 45vh, 40rem);
    tab-size: 2;
  }
  input,
  select,
  label {
    max-width: 100%;
    min-width: 0;
  }
  input[type='number'] {
    width: 7rem;
  }
  pre {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    font-size: var(--sm);
  }
</style>
