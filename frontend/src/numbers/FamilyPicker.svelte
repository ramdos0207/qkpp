<script lang="ts">
  import { tick } from 'svelte'
  import { jstDay, prefs } from '../app'
  import {
    catalogue,
    category,
    customLimit,
    parseShape,
    spelling,
    square,
    teachingText,
  } from './families'
  import { status, recommend, type Journal } from './family-reviews'

  export let shape: string
  export let journal: Journal
  export let personal: string[]
  export let busy: boolean
  export let start: (name: string) => void
  export let forget: (name: string) => void
  let expanded = false
  let text = ''
  let field: HTMLInputElement
  let error = ''
  let removal = ''
  $: numeric = $prefs.notation === 'numbers'
  $: section = category(shape)
  $: custom =
    personal.includes(shape) || section !== catalogue.length ? personal : [shape, ...personal]
  $: options = catalogue[section]?.shapes ?? custom

  function pick(name: string) {
    if (!name || busy) return
    error = ''
    removal = ''
    expanded = false
    start(name)
  }
  function changeSection(index: number) {
    pick(recommend(catalogue[index]?.shapes ?? custom, journal, $jstDay))
  }
  function insert() {
    field.setRangeText(
      square,
      field.selectionStart ?? text.length,
      field.selectionEnd ?? text.length,
      'end',
    )
    text = field.value
    field.focus()
  }
  async function edit() {
    text = shape
    await tick()
    field.focus()
    field.select()
  }
  function create() {
    const value = parseShape(text)
    if (!value) {
      error = '□を1つとA〜Kの札を1〜7枚指定してください。同じ札は4枚までです。'
      return
    }
    pick(value)
  }
</script>

<div class="picker">
  <label class="field">
    練習の範囲
    <select
      value={section}
      disabled={busy}
      on:change={(e) => changeSection(Number(e.currentTarget.value))}
    >
      {#each catalogue as entry, i}
        <option value={i}>{teachingText(entry.title, numeric)}</option>
      {/each}
      {#if custom.length}
        <option value={catalogue.length}>自分の並び</option>
      {/if}
    </select>
  </label>
  <label class="field">
    札の並び
    <select value={shape} disabled={busy} on:change={(e) => pick(e.currentTarget.value)}>
      {#each options as name, i}
        {@const state = status(journal[name], $jstDay)}
        <option value={name}>{i + 1}. {spelling(name, numeric)}{state ? '　' + state : ''}</option>
      {/each}
    </select>
  </label>
  <button
    disabled={busy}
    aria-expanded={expanded}
    on:click={() => {
      expanded = !expanded
      if (expanded) void edit()
    }}
  >
    {expanded ? '閉じる' : '並びを作る'}
  </button>
</div>
{#if expanded}
  <div class="panel stack">
    <form class="row" on:submit|preventDefault={create}>
      <label class="field">
        □を含む2〜8枚
        <input
          bind:value={text}
          bind:this={field}
          maxlength="20"
          class="number"
          placeholder="82□"
          disabled={busy}
          autocomplete="off"
          spellcheck="false"
        />
      </label>
      <button type="button" disabled={busy} on:click={insert}>□を入れる</button>
      <button disabled={busy || !text.trim()} class="primary">練習する</button>
    </form>
    <small>
      □は「?」でも入力できます。数字の1はAとして扱います。10〜13はT・J・Q・Kと入力してください。Xは使いません。
    </small>
    <div class="row">
      <span>例</span>
      {#each ['82□', 'K□J', '□QK', 'QQ□'] as name}
        <button type="button" disabled={busy} on:click={() => (text = name)}>{name}</button>
      {/each}
    </div>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <small>自分で作った並びは結果を確認すると、この端末に{customLimit}件まで残せます。</small>
    {#if personal.length}
      <details>
        <summary>自分の並びを管理（{personal.length}/{customLimit}件）</summary>
        <div class="manage">
          {#each personal as name}
            <div class="spread">
              <button class="link number" disabled={busy} on:click={() => pick(name)}>
                {spelling(name, numeric)}
              </button>
              <button
                class="link"
                disabled={busy}
                aria-label={name + 'を削除'}
                on:click={() => (removal = name)}
              >
                削除
              </button>
            </div>
            {#if name === removal}
              <p>{spelling(name, numeric)}の記録とメモを削除します。</p>
              <div class="row">
                <button
                  class="danger"
                  disabled={busy}
                  on:click={() => {
                    forget(name)
                    removal = ''
                  }}
                >
                  削除する
                </button>
                <button on:click={() => (removal = '')}>戻る</button>
              </div>
            {/if}
          {/each}
        </div>
      </details>
    {/if}
  </div>
{/if}

<style>
  .picker {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr) auto;
    align-items: end;
    gap: 12px;
  }
  .row {
    align-items: end;
  }
  .row .field {
    flex: 1 1 192px;
  }
  .manage {
    overflow: auto;
    max-height: 240px;
    padding: 8px 4px;
  }
  .manage .spread {
    border-bottom: 2px solid var(--line);
  }
  @media (max-width: 767px) {
    .picker {
      grid-template-columns: minmax(0, 1fr) auto;
      gap: 8px;
    }
    .picker label:first-child {
      grid-column: 1 / -1;
    }
  }
</style>
