<script lang="ts">
  import { call, dateText, online, toast } from '../app'
  import type { Shared } from './types'
  import RuleDiff from './RuleDiff.svelte'
  export let copy: (id: string) => void
  export let edit: (r: Shared) => void
  export let trial: (r: Shared) => void
  export let refreshed: () => void

  let dialog: HTMLDialogElement
  let latest: Shared | undefined
  let selected: Shared | undefined
  let loading = false
  let error = ''
  let deleting = false
  let token = 0
  $: previous = latest && selected && latest.id !== selected.id
  const get = (id: string) => call<Shared>('rules.get', { id })

  export async function open(rule: Shared) {
    latest = undefined
    selected = undefined
    if (!dialog.open) dialog.showModal()
    await choose(rule.id, true)
  }
  async function choose(id: string, initial = false) {
    const tag = ++token
    loading = true
    error = ''
    deleting = false
    try {
      let item = await get(id)
      const current = item.id === item.latest ? item : await get(item.latest)
      const prior = current.history?.[1]
      if (initial && item.id === current.id && prior) item = await get(prior.id)
      if (tag !== token) return
      if (item.latest !== current.id || !current.history?.some((row) => row.id === item.id))
        throw new Error('この作品の公開状態が変わりました。履歴を開き直してください。')
      latest = current
      selected = item
    } catch (e) {
      if (tag === token) error = (e as Error).message
    } finally {
      if (tag === token) loading = false
    }
  }
  function use(r: Shared, preview = false) {
    dialog.close()
    if (preview) trial(r)
    else edit(r)
  }
  async function remove() {
    if (!latest || !selected || loading || !previous || !selected.own) return
    const current = latest.id
    loading = true
    try {
      await call('rules.delete', { id: selected.id, latest: current })
      toast('選んだ旧版の公開を取り消しました。')
      refreshed()
      if (dialog.open) await choose(current, true)
    } catch (e) {
      error = (e as Error).message
    } finally {
      loading = false
      deleting = false
    }
  }
</script>

<dialog bind:this={dialog} aria-labelledby="version-name" on:close={() => token++}>
  <div class="stack">
    <div class="spread">
      <h2 id="version-name">公開履歴</h2>
      <button class="link" on:click={() => dialog.close()}>閉じる</button>
    </div>
    {#if loading}<small role="status">版を確認しています。</small>{/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    {#if latest && selected}
      {@const current = latest}
      {@const item = selected}
      <div class="spread">
        <h3>{current.name}</h3>
        <small>{current.author} ・ 全{current.versions}版</small>
      </div>
      <label class="field">
        版を選択
        <select
          value={item.id}
          disabled={loading || !$online}
          on:change={(e) => choose(e.currentTarget.value)}
        >
          {#each current.history ?? [] as row}
            <option value={row.id}>
              第{row.version}版{row.id === current.id ? '（最新）' : ''}　{row.at
                ? dateText(row.at)
                : '公開日時の記録なし'}　{row.summary}
            </option>
          {/each}
        </select>
      </label>
      {#if item.summary}<p>{item.summary}</p>{/if}
      <div class="row">
        <button disabled={loading} class="primary" on:click={() => use(item)}>
          この版から編集
        </button>
        <button disabled={loading} on:click={() => use(item, true)}>この版で試し対局</button>
        <button class="link" on:click={() => copy(item.id)}>この版のリンクをコピー</button>
      </div>
      {#if previous}
        {#if current.summary}
          <p>最新版　{current.summary}</p>
        {/if}
        <div class="panel">
          {#key item.id}
            <RuleDiff
              before={item.settings}
              after={current.settings}
              oldLabel={'第' + item.version + '版'}
              newLabel={'第' + current.version + '版（最新）'}
            />
          {/key}
        </div>
        {#if item.source !== current.source}
          <details>
            <summary>変更されたソースを確認</summary>
            <h3>第{item.version}版</h3>
            <pre>{item.source || 'ソースなし'}</pre>
            <h3>第{current.version}版</h3>
            <pre>{current.source || 'ソースなし'}</pre>
          </details>
        {/if}
        <div class="row">
          <button disabled={loading} on:click={() => use(current)}>最新版を開く</button>
          <button disabled={loading} on:click={() => use(current, true)}>最新版で試し対局</button>
        </div>
        {#if item.own}
          {#if deleting}
            <p>第{item.version}版へのリンクが開けなくなります。ほかの版と対局記録は残ります。</p>
            <div class="row">
              <button class="danger" disabled={loading || !$online} on:click={remove}>
                第{item.version}版だけ削除
              </button>
              <button disabled={loading} on:click={() => (deleting = false)}>キャンセル</button>
            </div>
          {:else}
            <button disabled={loading} class="link" on:click={() => (deleting = true)}>
              この旧版の公開を取り消す
            </button>
          {/if}
        {/if}
      {/if}
      <small class="muted">
        履歴には公開中の新しい10版までを表示します。同じ名前で更新しても、対局中の卓には影響しません。
      </small>
    {/if}
  </div>
</dialog>

<style>
  dialog {
    width: 720px;
  }
  pre {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    font-size: var(--sm);
  }
</style>
