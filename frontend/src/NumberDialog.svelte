<script lang="ts">
  import { features, pageEnabled } from './features'
  import { onMount } from 'svelte'
  import { X } from 'lucide-svelte'
  import { compute, longInfo, type Info, type LongInfo } from './numbers/compute'
  import LongRecipes from './numbers/LongRecipes.svelte'
  import { modalNumber, modalOwner, dateText } from './app'
  import { query } from './query'
  import Card from './Card.svelte'
  export let number: string
  let dialog: HTMLDialogElement
  let info: Info | LongInfo | undefined
  const long = number.length > 64
  let error = ''
  let offset = 0
  const owner = $modalOwner
  const handle = owner === '*' ? '' : owner
  let recordOffset = 0
  const recordPage = 50
  let showSite = owner === '*'
  $: request = query('stats.detail', { number, handle, offset: recordOffset }, features.stats)
  $: detail = $request.data
  $: first = detail?.earliest
  $: achieved = new Set<string>(detail?.recipes)
  $: if (detail && recordOffset && recordOffset >= detail.total) resetRecords()
  function resetRecords() {
    recordOffset = 0
  }
  const labels: Record<string, string> = {
    play: '対局で出した',
    seen: '相手が出した',
    factor: '素因数',
    learn: '学習',
    miss: '誤宣言',
    lookup: '調べた',
    custom: '自己申告',
  }
  onMount(() => {
    dialog.showModal()
    void load(0)
    return () => dialog?.close()
  })
  async function load(start: number) {
    try {
      info = long
        ? await longInfo(number)
        : await compute<Info>({ op: 'info', input: number, offset: start })
      offset = start
      error = ''
    } catch (e) {
      error = (e as Error).message
    }
  }
</script>

<dialog
  closedby="any"
  bind:this={dialog}
  aria-labelledby="numTitle"
  on:close={() => modalNumber.set('')}
>
  <div class="stack">
    <div class="spread">
      <b class="muted">
        {features.stats ? '素数図鑑' : '数の詳細'}
        {info?.index ? 'No.' + info.index : ''}
      </b>
      <button class="bare" aria-label="閉じる" on:click={() => dialog.close()}>
        <X size={24} />
      </button>
    </div>
    <div class="row">
      <h2 class="number" id="numTitle" class:long class:accent={info?.prime}>{number}</h2>
      {#if info}<strong>
          {info.prime
            ? info.probable
              ? '素数（確率的判定）'
              : '素数'
            : number === '0' || number === '1'
              ? '素数でも合成数でもありません'
              : '合成数'}
        </strong>
      {:else if !error}<span role="status" class="muted">判定中…</span>{/if}
    </div>
    {#if error}<p class="error">{error}</p>{/if}
    {#if info}
      {#if long && info.probable}
        <small>32種類の底で素数判定を行いました。素数であることの証明はしていません。</small>
      {/if}
      {#if info.tags.length}<div class="row">
          {#each info.tags as tag}<span class="tag">{tag}</span>{/each}
        </div>{/if}
    {/if}
    {#if detail?.first}<small>新種発見　{detail.first.name}</small>{/if}
    {#if first && !showSite}
      <div class="panel spread">
        <div>
          <b>最初の出会い</b>
          <p>{dateText(first.at)}　{labels[first.kind]} {first.cards}</p>
          {#if first.opponents?.length}<small class="muted">
              対戦相手　{first.opponents.join('・')}
            </small>{/if}
        </div>
        {#if first.link?.startsWith('/replay/')}
          <a href={'#' + first.link} on:click={() => dialog.close()}>局面を見る</a>
        {/if}
      </div>
    {/if}
    {#if info && typeof info.total === 'string'}
      <LongRecipes {number} count={info.total} initial={info.recipes} {achieved} />
    {:else if info && typeof info.total === 'number'}
      <section class="stack">
        <h3>札での作り方　{info.total}通り</h3>
        {#each info.recipes as recipe}
          <div class="row">
            {#each recipe as card}<Card {card} size={36} />{/each}
            {#if achieved.has(recipe)}<b class="accent"> 達成 </b>{/if}
          </div>
        {/each}
        {#if offset || info.total > info.recipes.length}
          <div class="row">
            <button disabled={!offset} on:click={() => load(offset - 64)}>前へ</button>
            <button
              disabled={offset + info.recipes.length >= info.total}
              on:click={() => load(offset + 64)}
            >
              次へ
            </button>
          </div>
        {/if}
      </section>
    {/if}
    {#if $request.error}
      <p role="alert" class="error">{$request.error}</p>
    {:else if detail}
      <div class="tabs">
        <button class:active={!showSite} on:click={() => (showSite = false)}>
          {handle ? '@' + handle + 'の記録' : '自分の記録'}
        </button><button class:active={showSite} on:click={() => (showSite = true)}>
          公開対局
        </button>
      </div>
      {#if !showSite && detail.total > recordPage}
        <nav class="row" aria-label="出会いの記録">
          <button disabled={!recordOffset} on:click={() => (recordOffset -= recordPage)}>
            前へ
          </button>
          <span aria-live="polite" class="number">
            {recordOffset + 1}〜{recordOffset + detail.personal.length}件 / {detail.total}件
          </span>
          <button
            disabled={recordOffset + recordPage >= detail.total}
            on:click={() => (recordOffset += recordPage)}
          >
            次へ
          </button>
        </nav>
      {/if}
      {#each showSite ? detail.site : detail.personal as entry}
        <div class="spread">
          <div>
            {#if showSite}
              <b>{entry.user?.name || 'プレイヤー'}</b>
            {:else if entry.hnp}
              <b>初めて出した素数</b>
            {:else}
              <b>{labels[entry.kind] || entry.kind}</b>
            {/if}
            {#if entry.discovery}<b class="status-dot">新種発見</b>{/if}
            <br /><small class="muted">
              {dateText(entry.at)}　{entry.cards || ''}
              {entry.opponents?.join('・') || ''}
            </small>
          </div>
          {#if entry.link && pageEnabled(entry.link)}<a
              href={'#' + entry.link}
              on:click={() => dialog.close()}
            >
              開く
            </a>{/if}
        </div>
      {:else}<p class="muted">まだ記録がありません。</p>{/each}
    {/if}
    {#if !long}
      <a href={'#/math/lookup/' + number} on:click={() => dialog.close()}>素数判定で詳しく調べる</a>
    {/if}
  </div>
</dialog>

<style>
  dialog {
    width: 560px;
    overflow-wrap: anywhere;
  }
  h2 {
    font-size: var(--xxl);
  }
  h2.long {
    font-size: var(--lg);
  }
</style>
