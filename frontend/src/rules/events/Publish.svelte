<script lang="ts">
  import { Save } from '@lucide/svelte'
  import type { Publication, PublishData } from './types'

  interface Props {
    opened: Publication | undefined
    publish: (data: PublishData) => Promise<void>
  }

  let { opened, publish }: Props = $props()

  let dialog = $state<HTMLDialogElement>()!
  let name = $state('')
  let summary = $state('')
  let error = $state('')
  let saving = $state(false)
  const updating = $derived(opened?.own && opened.name === name.trim())

  function show() {
    name = opened?.own ? opened.name : ''
    summary = error = ''
    dialog.showModal()
  }

  async function submit() {
    if (saving || !name.trim()) return
    saving = true
    error = ''
    try {
      await publish({
        name: name.trim(),
        summary: summary.trim(),
        previous: updating && opened ? opened.latest : '',
      })
      dialog.close()
    } catch (e) {
      error = (e as Error).message
    } finally {
      saving = false
    }
  }
</script>

<button class="primary" aria-haspopup="dialog" onclick={show}>
  <Save size={16} />保存
</button>
<dialog
  closedby="any"
  bind:this={dialog}
  aria-labelledby="publish-title"
  oncancel={(event) => {
    if (saving) event.preventDefault()
  }}
>
  <form
    class="stack"
    onsubmit={(event) => {
      event.preventDefault()
      submit()
    }}
  >
    <h2 id="publish-title">{updating ? '新しい版として保存' : '公開プリセットとして保存'}</h2>
    {#if updating && opened}
      {#if opened.id === opened.latest}
        <p>「{opened.name}」の v{opened.version} に続く版を公開します。</p>
      {:else}
        <p>
          v{opened.version} からの変更を、最新版 v{opened.history[0].version} に続く版として公開します。
        </p>
      {/if}
      {#if opened.history.length >= 10}
        <p class="warning">
          公開できるのは最新10版です。新しい版を追加すると最も古い版の公開が取り消されます。
        </p>
      {/if}
    {/if}
    <label class="field">
      作品名<input
        aria-label="作品名"
        required
        bind:value={name}
        maxlength="40"
        disabled={saving}
      />
      {#if opened?.own}<small class="muted">名前を変えると別の作品として公開します。</small>{/if}
    </label>
    <label class="field">
      説明<input bind:value={summary} maxlength="160" disabled={saving} />
    </label>
    <p>作品名と説明に加え、TOML とルールのソースも全員に公開されます。</p>
    {#if error}<pre role="alert" class="error">{error}</pre>{/if}
    <div class="row">
      <button type="button" disabled={saving} onclick={() => dialog.close()}>キャンセル</button>
      <button type="submit" class="primary" disabled={saving || !name.trim()}>
        {saving ? '保存中…' : updating ? '新版を公開' : '公開して保存'}
      </button>
    </div>
  </form>
</dialog>

<style>
  dialog {
    width: 480px;
  }
  small {
    font-weight: 400;
  }
  .row {
    justify-content: end;
  }
  pre {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    font-size: var(--sm);
  }
</style>
