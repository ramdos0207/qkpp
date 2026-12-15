<script lang="ts">
  import { tick } from 'svelte'
  import { FileDown, FileUp } from 'lucide-svelte'
  import { saveFile } from '../play/download'
  import { ruleChanges, openHandsNotice } from '../play/setup'
  import { activeRules, presetLabel, preset, systemRules } from './types'
  import { readProject, writeProject, type Project } from './transfer'

  export let current: (() => Project) | undefined = undefined
  export let disabled: boolean
  export let load: (file: Project) => void
  export let preview: (file: Project) => void
  export let editing = false
  let dialog: HTMLDialogElement
  let input: HTMLInputElement
  let pending = false
  let error = ''
  let serial = 0
  let project: Project | undefined
  let mode: 'read' | 'write' = 'read'
  let includeCode = false
  let includeSuite = false
  let title = ''
  $: cfg = project?.settings
  $: available = Object.keys(project?.sources ?? {}).length
  $: diff = cfg ? ruleChanges(preset(cfg.preset), cfg) : []

  async function open(file?: File) {
    const request = ++serial
    error = ''
    project = undefined
    pending = !!file
    mode = file ? 'read' : 'write'
    includeCode = false
    includeSuite = false
    await tick()
    if (!dialog.open) dialog.showModal()
    try {
      const next = file ? await readProject(file) : current?.()
      if (request !== serial) return
      project = next
      title = next?.name || (next ? presetLabel(next.settings) : '')
    } catch (e) {
      if (request === serial) error = (e as Error).message
    } finally {
      if (request === serial) pending = false
    }
  }
  function save() {
    if (!project) return
    try {
      const { suite, sources } = project
      const file = writeProject({
        ...project,
        name: title,
        sources: includeCode ? sources : {},
        suite: includeSuite ? suite : undefined,
      })
      const filename = title.trim().replace(/[\\/:*?"<>|]/g, '_')
      saveFile(file, 'QK++-' + filename + '.qk.json')
      dialog.close()
    } catch (e) {
      error = (e as Error).message
    }
  }
  function accept(play: boolean) {
    if (!project) return
    dialog.close()
    if (play) preview(project)
    else load(project)
  }
</script>

<input
  type="file"
  accept=".json,application/json"
  hidden
  bind:this={input}
  on:change={() => {
    const file = input.files?.[0]
    input.value = ''
    if (file) void open(file)
  }}
/>
<button
  class="file"
  aria-label="ファイルを開く"
  title="ファイルを開く"
  {disabled}
  on:click={() => input.click()}
>
  <FileUp size={16} /><span>ファイルを開く</span>
</button>
{#if current}
  <button
    class="file"
    aria-label="ファイルに保存"
    title="ファイルに保存"
    {disabled}
    on:click={() => open()}
  >
    <FileDown size={16} /><span>ファイルに保存</span>
  </button>
{/if}

<dialog
  bind:this={dialog}
  aria-labelledby="rules-transfer"
  on:close={() => {
    serial++
    project = undefined
  }}
>
  <div class="stack">
    <div class="spread">
      <h2 id="rules-transfer">
        {mode === 'read' ? 'ルールファイルの確認' : 'プリセットを持ち出す'}
      </h2>
      <button class="link" on:click={() => dialog.close()}>閉じる</button>
    </div>
    {#if pending}
      <p role="status">設定とWasmを端末で確認しています。</p>
    {:else if project && cfg}
      {#if mode === 'write'}
        <label class="field">
          ファイル用の名前
          <input bind:value={title} maxlength="40" />
        </label>
      {:else}
        <h3>{project.name}</h3>
      {/if}
      <div>
        <b>
          基本ルール {activeRules(cfg).length}個 ・ 追加のWasm {cfg.modules.length}個 ・ {project.seats}人用
        </b>
        <p>
          {activeRules(cfg)
            .map((id) => systemRules[id].name)
            .join('、') || '基本ルールなし'}
        </p>
        {#if cfg.openHands}<b>{openHandsNotice(cfg)}</b>{/if}
        {#if cfg.modules.length}
          <details>
            <summary>追加ルールとハッシュ</summary>
            {#each cfg.modules as mod}
              <p>
                {mod.name}{mod.replaces
                  ? '（' + systemRules[mod.replaces].name + 'を差し替え）'
                  : ''}
              </p>
              <small class="num muted hash">{mod.hash}</small>
            {/each}
          </details>
        {/if}
      </div>
      {#if mode === 'read'}
        <p>比較用の局面 {project.suite?.scenarios.length ?? 0}件 ・ 編集用のソース {available}件</p>
        {#if diff.length}
          <details>
            <summary>{presetLabel(preset(cfg.preset))}との違い</summary>
            {#each diff as line}<p>{line}</p>{/each}
          </details>
        {/if}
        {#if available}
          <small class="muted">
            判定に使うWasmと添付ソースの内容が一致するかは未確認です。ソースは編集して再ビルドするときだけ使います。
          </small>
        {/if}
        <small class="muted">
          この操作では公開も下書き保存もしません。試し対局では現在の編集内容を残します。{editing
            ? '編集で開くと、編集中のプリセットを置き換えます。'
            : ''}
        </small>
        <div class="row">
          <button class="primary" on:click={() => accept(false)}>プリセットを編集</button>
          <button on:click={() => accept(true)}>試し対局</button>
        </div>
      {:else}
        {#if project.suite?.scenarios.length}
          <label class="check">
            <input
              type="checkbox"
              bind:checked={includeSuite}
            />比較用の局面と期待する判定も含める（{project.suite.scenarios.length}件）
          </label>
        {/if}
        {#if available}
          <label class="check">
            <input
              type="checkbox"
              bind:checked={includeCode}
            />編集用のソースと試した手も含める（{available}件）
          </label>
        {/if}
        <small class="muted">
          名前、人数、ルールの組み合わせ、設定値、自作WasmをJSONに保存します。読み込むと非レートになります。共有する前に個人情報や秘密の情報が含まれていないか確認してください。
        </small>
        <button class="primary" disabled={!title.trim()} on:click={save}>JSONを保存</button>
      {/if}
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
  </div>
</dialog>

<style>
  .file {
    gap: 8px;
    font-size: var(--sm);
  }
  dialog {
    width: 560px;
  }
  details {
    margin-top: 8px;
    font-size: var(--sm);
  }
  .hash {
    display: block;
    overflow-wrap: anywhere;
  }
  @media (max-width: 767px) {
    .file {
      width: 40px;
      padding-inline: 0;
    }
    .file span {
      display: none;
    }
  }
</style>
