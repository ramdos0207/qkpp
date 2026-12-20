<script lang="ts">
  import { dateText, me } from '../app'
  import { download, type Sheet } from './board'
  import {
    caption,
    copiesLimit,
    discardCopy,
    ownerOf,
    sameSheet,
    savedSheets,
    shelfChanged,
    shelfPrefix,
  } from './sheet-shelf'
  export let current: Sheet
  export let open: (data: Sheet) => void
  export let busy: boolean
  export let records: { id: string; text: string; offline: boolean; mine: boolean }[]

  let query = ''
  let guest = false
  function reload(e: StorageEvent) {
    if (!e.key || e.key.startsWith('qk.' + shelfPrefix)) shelfChanged.update((n) => n + 1)
  }
  function list(owner: string, _n: number) {
    return savedSheets(owner)
  }
  $: owner = ownerOf($me)
  $: scope = guest ? 'guest' : owner
  $: items = list(scope, $shelfChanged)
  $: other = owner === 'guest' ? 0 : list('guest', $shelfChanged).length
  $: term = query.trim().normalize('NFKC').toUpperCase()
  $: shown = items.filter(
    ({ data: s }) =>
      !term || (s.title + '\n' + s.text).normalize('NFKC').toUpperCase().includes(term),
  )
</script>

<svelte:window on:storage={reload} />

{#if items.length || other || guest}
  <details>
    <summary>
      この端末の控え（{items.length}件）{!guest && other ? '　ゲストの控え ' + other + '件' : ''}
    </summary>
    <div class="stack body">
      {#if owner !== 'guest' && (other || guest)}
        <div class="tabs">
          <button class:active={!guest} aria-pressed={!guest} on:click={() => (guest = false)}>
            自分の控え
          </button>
          <button class:active={guest} aria-pressed={guest} on:click={() => (guest = true)}>
            ゲストの控え
          </button>
        </div>
      {/if}
      <small>
        控えは{copiesLimit}件までです。開くと表示中の数譜も控えに残します。{scope === 'guest'
          ? 'ゲストの控えは同じブラウザを使う人も開けます。'
          : 'この端末で同じアカウントから開けます。'}
      </small>
      {#if items.length > 4 || query}
        <label class="field">
          控えを検索
          <input type="search" bind:value={query} placeholder="対局名、名前、札" />
        </label>
      {/if}
      <div class="items">
        {#each shown as row (row.id)}
          {@const data = row.data}
          {@const here = sameSheet(current, data)}
          {@const saved = records.find(
            (r) => r.mine && r.text === data.text && r.offline === data.offline,
          )}
          <div class="entry stack">
            <div class="spread">
              <strong>{caption(data)}</strong>
              <small>{dateText(row.at)}</small>
            </div>
            <div class="row">
              <small>
                {data.offline ? '対面' : '自己申告'}　{data.text.trimEnd().split('\n').length}行
              </small>
              {#if saved}<a href={'#/math/records/' + saved.id}>登録した記録へ</a>{/if}
            </div>
            <div class="row">
              <button disabled={busy || here} on:click={() => open(structuredClone(data))}>
                {here ? '表示中' : '控えを開く'}
              </button>
              <button disabled={busy} on:click={() => download(data.text, caption(data))}>
                ファイル保存
              </button>
              <button class="link" disabled={busy} on:click={() => discardCopy(scope, row)}>
                削除
              </button>
            </div>
          </div>
        {:else}<p>{items.length ? '条件に合う控えがありません。' : '控えはありません。'}</p>{/each}
      </div>
    </div>
  </details>
{/if}

<style>
  .body {
    padding-top: 12px;
  }
  .entry {
    gap: 8px;
    padding: 12px 0;
    border-bottom: 2px solid var(--line);
  }
  .items {
    max-height: 480px;
    overflow: auto;
  }
</style>
