<script lang="ts">
  import { dateText, toast } from '../app'
  import { changeEntry, library, searchRule, type Entry } from './library'
  import { moduleKey, systemRules } from './types'
  export let edit: (entry: Entry) => void
  export let combine: (entry: Entry) => void
  export let tryRule: (entry: Entry) => void
  let search = ''
  let current: Entry | undefined
  let note = ''
  let confirming = false
  $: matches = $library.filter((r) => searchRule(r.rule, search, r.note))
  function write(row: Entry, remove = false) {
    try {
      changeEntry(row, remove ? undefined : note)
      current = undefined
      toast(remove ? '手元の一覧から外しました。' : 'メモを保存しました。')
    } catch (e) {
      toast((e as Error).message, true)
    }
  }
</script>

<section class="stack">
  <div class="spread">
    <h2>手元のルール　{$library.length}件</h2>
    {#if $library.length}
      <input
        type="search"
        aria-label="手元のルールを検索"
        placeholder="名前・設定・メモで検索"
        bind:value={search}
      />
    {/if}
  </div>
  <small class="muted">
    ルールを試してから「手元に保存」を押すと、この端末の待合室や別のプリセットで使えます。判定処理と設定の初期値を64件まで保存します。
  </small>
  {#each matches as row (moduleKey(row.rule))}
    {@const m = row.rule}
    <article class="stack">
      <div class="spread">
        <h3>{m.name}</h3>
        <small class="muted">
          {dateText(row.at)}　<span class="num">{m.hash.slice(0, 8)}</span>
        </small>
      </div>
      <small>
        {m.replaces ? systemRules[m.replaces].name + 'の差し替え' : '追加ルール'}{m.params.length
          ? '　' + m.params.map((p) => p.description).join('・')
          : ''}
      </small>
      {#if row.note}<p>{row.note}</p>{/if}
      <div class="row">
        <button on:click={() => combine(row)}>組み込む</button>
        <button on:click={() => tryRule(row)}>試し対局</button>
        {#if row.maker}<button on:click={() => edit(row)}>編集</button>{/if}
        <button
          class="link"
          on:click={() => {
            current = row
            confirming = false
            note = row.note
          }}
        >
          メモ
        </button>
        <button
          class="link"
          on:click={() => {
            current = row
            confirming = true
          }}
        >
          一覧から外す
        </button>
      </div>
      {#if current && moduleKey(current.rule) === moduleKey(m)}
        {#if confirming}
          <small>
            保存した処理とメモを一覧から外します。すでに組み込んだプリセットや部屋には残ります。
          </small>
        {:else}
          <label class="field">
            自分用のメモ
            <input
              maxlength="160"
              bind:value={note}
              placeholder="例　4人戦向け。配札を7枚にして使う"
            />
          </label>
          <small>メモはこの端末にだけ保存し、プリセットには含めません。</small>
        {/if}
        <div class="row">
          <button class:danger={confirming} on:click={() => current && write(current, confirming)}>
            {confirming ? '外す' : 'メモを保存'}
          </button>
          <button on:click={() => (current = undefined)}>キャンセル</button>
        </div>
      {/if}
    </article>
  {:else}
    {#if search}<small>一致するルールがありません。検索語を変えてください。</small>{/if}
  {/each}
</section>

<style>
  input {
    max-width: 100%;
  }
  article.stack {
    gap: 8px;
    border-bottom: 2px solid var(--line);
    padding-bottom: 16px;
  }
  p {
    white-space: pre-wrap;
  }
</style>
