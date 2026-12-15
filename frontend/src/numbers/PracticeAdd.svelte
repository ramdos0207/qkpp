<script lang="ts">
  import { me, toast } from '../app'
  import { digits } from './notation'
  import {
    addPractice,
    noteLimit,
    practiceNote,
    readPractice,
    savePracticeNote,
    practiceToken,
  } from './practice'
  export let input: string
  export let showNumber = false
  export let newTab = false
  export let memo = false
  export let onAdded: ((list: string[]) => void) | undefined = undefined

  $: token = practiceToken(input)
  $: value = digits(token)
  $: list = readPractice($me.id)
  $: known = list.some((v) => digits(v) === value)
  $: saved = memo && known ? practiceNote($me.id, token) : ''
  $: note = saved
  function add() {
    try {
      list = addPractice($me.id, token)
      onAdded?.(list)
      toast(value + 'をこの端末の暗記リストに追加しました。')
    } catch (e) {
      toast((e as Error).message, true)
      list = readPractice($me.id)
    }
  }
  function save() {
    try {
      savePracticeNote($me.id, token, note)
      saved = note.trim()
      toast(saved ? '覚え方をこの端末に保存しました。' : '覚え方のメモを消しました。')
    } catch (e) {
      toast((e as Error).message, true)
    }
  }
</script>

{#if token}
  {#if known}
    {#if !onAdded}
      <a
        href={'#/learn/drill/personal/' + value}
        class="number"
        target={newTab ? '_blank' : undefined}
        rel="noopener"
      >
        {showNumber ? value + 'を練習' : '暗記リストを開く'}
      </a>
    {/if}
    {#if memo}
      <details class="memo">
        <summary>{saved ? '覚え方のメモを見る・編集する' : '覚え方をメモする'}</summary>
        <div class="stack">
          <label class="field">
            {value}の覚え方
            <textarea rows="2" maxlength={noteLimit} bind:value={note}></textarea>
          </label>
          <small>
            この端末の暗記練習でヒントを開くと表示されます。{note.length}/{noteLimit}文字
          </small>
          <div>
            <button type="button" on:click={save} disabled={note.trim() === saved}>
              {note.trim() || !saved ? 'メモを保存' : 'メモを消す'}
            </button>
          </div>
        </div>
      </details>
    {/if}
  {:else}
    <button type="button" class="number" title="この端末の暗記リストに追加" on:click={add}>
      {showNumber ? value + 'を追加' : '暗記リストに追加'}
    </button>
  {/if}
{/if}

<style>
  .memo {
    padding-top: 8px;
    width: 100%;
    text-align: left;
  }
  .memo .stack {
    gap: 8px;
    padding-top: 8px;
  }
</style>
