<script lang="ts">
  import LineMarks from './LineMarks.svelte'
  import type { Action } from '../rules/types'
  import { tick } from 'svelte'
  import { Bookmark } from 'lucide-svelte'
  import { me, online, toast } from '../app'
  import { query } from '../query'
  import { notePosition, noteStates, writeNote, type Note, type NoteState } from './notes'

  export let id: string
  export let index: number
  export let total: number
  export let masked: boolean
  export let disabled: boolean
  export let pause: () => void
  export let restore: (line: Action[]) => void
  export let seek: (index: number) => void
  const rows = query<Note[]>('stats.notes', { id })
  let editor: HTMLDialogElement
  let original: Note | undefined
  let memo = ''
  let state: NoteState = 'later'
  let error = ''
  let saving = false
  $: notes = ($rows.data ?? []).slice().sort((a, b) => a.index - b.index)
  $: current = notes.find((n) => n.index === index)
  $: blocked = disabled || !$online || saving || !$rows.data

  function empty(): Note {
    return { id, index, memo: '', state: index === total ? 'keep' : 'later', at: 0, game: null }
  }
  async function edit(n: Note) {
    pause()
    original = n
    state = n.state
    memo = n.memo
    error = ''
    await tick()
    if (!editor.open) editor.showModal()
  }
  async function save(note: Note, next: NoteState | 'delete', text = note.memo) {
    if (saving) return
    pause()
    saving = true
    error = ''
    try {
      await writeNote(note, next, text)
      editor.close()
      toast(
        next === 'delete'
          ? 'しおりを外しました。'
          : note.at
            ? 'しおりを更新しました。'
            : 'しおりを付けました。',
      )
    } catch (e) {
      const message = (e as Error).message
      if (editor.open) error = message
      else toast(message, true)
    } finally {
      saving = false
    }
  }
</script>

<div class="tools">
  <div class="row">
    <button
      class="bare bookmark"
      class:accent={current}
      disabled={blocked || (masked && !!current)}
      on:click={() => (current ? edit(current) : save(empty(), index === total ? 'keep' : 'later'))}
    >
      <Bookmark size={16} fill={current ? 'currentColor' : 'none'} />
      {current ? noteStates[current.state] : 'しおりを付ける'}
    </button>
    {#if !masked}
      <button class="link" disabled={blocked} on:click={() => edit(current ?? empty())}>
        {current ? 'しおりを編集' : 'メモを書く'}
      </button>
    {/if}
    {#if notes.length && !masked}
      <select
        aria-label="この対局のしおりへ移動"
        value=""
        {disabled}
        on:change={(e) => {
          if (e.currentTarget.value) seek(Number(e.currentTarget.value))
          e.currentTarget.value = ''
        }}
      >
        <option value="">この局のしおり {notes.length}件</option>
        {#each notes as note}
          <option value={String(note.index)}>
            {notePosition(note.index, total)} ・ {noteStates[note.state]}
          </option>
        {/each}
      </select>
    {/if}
    <a href="#/history/notes">しおり一覧</a>
  </div>
  {#if !masked && current?.memo}
    <p class="memo">{current.memo}</p>
  {/if}
  {#if !masked && current?.lines?.length}
    <LineMarks {id} {index} note={current} {disabled} {restore} />
  {/if}
  {#if current && $me.guest}
    <small class="muted">
      ゲストのしおりは本日限りです。<a href="#/user/register">登録して引き継ぐ</a>
    </small>
  {/if}
  {#if $rows.error}<small class="error">{$rows.error}</small>{/if}
</div>

<dialog
  closedby="any"
  bind:this={editor}
  aria-labelledby="note-title"
  on:close={() => (original = undefined)}
>
  {#if original}
    <form class="stack" on:submit|preventDefault={() => original && save(original, state, memo)}>
      <div class="spread">
        <h2 id="note-title">{notePosition(original.index, total)}のしおり</h2>
        <small>自分のみ</small>
      </div>
      <label class="field">
        分類
        <select bind:value={state}>
          {#each Object.entries(noteStates) as [value, label]}
            <option {value}>{label}</option>
          {/each}
        </select>
      </label>
      <label class="field">
        メモ（任意）
        <textarea
          bind:value={memo}
          rows={5}
          maxlength="400"
          placeholder="この局面で考えたことや、次に試す手を残せます。"></textarea>
      </label>
      <small class="muted">局面リンクや数譜には含まれません。{memo.length} / 400文字</small>
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      {#if $rows.data && (current?.at ?? 0) !== original.at}
        <div class="stack">
          <small class="error">
            しおりが別の画面で変わりました。入力内容を控えてから最新の内容を開いてください。
          </small>
          <button type="button" on:click={() => edit(current ?? empty())}>最新の内容を開く</button>
        </div>
      {:else}
        <div class="row">
          <button class="primary" disabled={saving || !$online}>保存</button>
          {#if original.at}
            <button
              type="button"
              class="danger"
              disabled={saving || !$online}
              on:click={() => {
                if (
                  original &&
                  (original.lineCount
                    ? confirm('しおりとメモ、保存した手順を削除しますか？')
                    : !original.memo || confirm('メモとしおりを削除しますか？'))
                )
                  void save(original, 'delete')
              }}
            >
              しおりを外す
            </button>
          {/if}
        </div>
      {/if}
      <button class="link" type="button" on:click={() => editor.close()}>閉じる</button>
    </form>
  {/if}
</dialog>

<style>
  .tools {
    font-size: var(--sm);
    display: grid;
    gap: 4px;
    grid-template-columns: minmax(0, 1fr);
  }
  .row {
    gap: 8px 16px;
  }
  .tools button,
  .tools select {
    font-size: inherit;
    min-height: 36px;
  }
  .tools select {
    width: auto;
    padding-block: 4px;
    max-width: 100%;
  }
  dialog {
    width: 480px;
  }
  .memo {
    white-space: pre-wrap;
    background: var(--surface);
    border-left: 4px solid var(--accent);
    padding: 8px 12px;
  }
</style>
