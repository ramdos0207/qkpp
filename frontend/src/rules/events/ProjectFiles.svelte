<script lang="ts">
  import { Download, Upload, Save, X } from 'lucide-svelte'
  import type { Project } from './types'

  export let project: Project
  export let file: string
  export let saveDraft: () => void
  export let load: (next: Project) => void

  const format = 'QK++/preset/1'
  let modal: HTMLDialogElement
  let input: HTMLInputElement
  let error = ''
  $: filename = file ? file + '.ts' : 'preset.toml'

  function download(name: string, data: string) {
    const url = URL.createObjectURL(new Blob([data], { type: 'text/plain' }))
    const link = document.createElement('a')
    link.href = url
    link.download = name
    link.click()
    setTimeout(() => URL.revokeObjectURL(url), 1000)
  }
  async function read(list: FileList | null) {
    if (!list?.length) return
    try {
      const next = structuredClone(project)
      for (const f of Array.from(list)) {
        if (f.size > 512 * 1024) throw Error('1ファイル512KiB以内にしてください。')
        if (f.name.endsWith('.json')) {
          const data = JSON.parse(await f.text())
          if (data?.format !== format)
            throw Error('対応していない形式です。QK++で書き出したプリセット一式を選んでください。')
          if (
            typeof data?.toml !== 'string' ||
            !data.sources ||
            typeof data.sources !== 'object' ||
            Array.isArray(data.sources) ||
            Object.values(data.sources).some((v) => typeof v !== 'string')
          )
            throw Error('一式のファイルを確認してください。')
          next.toml = data.toml
          next.sources = data.sources
        } else if (f.name.endsWith('.toml')) next.toml = await f.text()
        else if (/^[A-Za-z_]\w*\.ts$/.test(f.name))
          next.sources[f.name.slice(0, -3)] = await f.text()
        else
          throw Error(
            'TOMLかルールの .ts ファイルを選んでください。ファイル名は英字か下線で始まる半角英数字と下線で指定します。',
          )
      }
      load(next)
      modal.close()
    } catch (e) {
      error = (e as Error).message
    } finally {
      input.value = ''
    }
  }
</script>

<button on:click={() => modal.showModal()} aria-haspopup="dialog">ファイル</button>
<dialog closedby="any" bind:this={modal} aria-label="ファイル" on:close={() => (error = '')}>
  <div class="stack">
    <div class="spread">
      <h2>ファイル</h2>
      <button class="icon" aria-label="閉じる" on:click={() => modal.close()}>
        <X size={20} />
      </button>
    </div>
    <button on:click={() => input.click()}><Upload size={16} />ファイルを読み込む</button>
    <input
      hidden
      bind:this={input}
      type="file"
      aria-label="プリセットのファイル"
      accept=".ts,.toml,.json"
      multiple
      on:change={() => read(input.files)}
    />
    <small class="muted">
      一式の .json または TOML とルールの .ts ファイル
      を選びます。一式を読み込むと編集中の内容がすべて置き換わります。
    </small>
    {#if error}<p role="alert" class="error">{error}</p>{/if}
    <hr />
    <button
      on:click={() => {
        modal.close()
        saveDraft()
      }}
    >
      <Save size={16} />この端末に下書き保存
    </button>
    <small class="muted">この端末の下書き1件を更新します。ほかの人には公開されません。</small>
    <h3>書き出し</h3>
    <div class="row">
      <button
        on:click={() =>
          download(
            'preset.qk.json',
            JSON.stringify({ format, toml: project.toml, sources: project.sources }, null, 2),
          )}
      >
        <Download size={16} />一式を書き出す
      </button>
      <small class="muted">preset.qk.json</small>
    </div>
    <div class="row">
      <button on:click={() => download(filename, file ? project.sources[file] : project.toml)}>
        <Download size={16} />このファイルを書き出す
      </button>
      <small class="muted">{filename}</small>
    </div>
  </div>
</dialog>
