<script lang="ts">
  import { onMount } from 'svelte'
  import { X } from 'lucide-svelte'
  import { compute, type Info } from './numbers/compute'
  import { call, modalNumber, online, dateText } from './app'
  import Card from './Card.svelte'
  export let number: string
  let dialog: HTMLDialogElement
  let info: Info | undefined
  let error = ''
  let offset = 0
  let detail: any
  let showSite = false
  const labels: Record<string, string> = {
    play: '対局で出した',
    seen: '相手が出した',
    factor: '素因数',
    learn: '学習',
    miss: '誤宣言',
    lookup: '調べた',
    offline: '対面',
    import: '自己申告',
  }
  onMount(() => {
    dialog.showModal()
    void load(0)
    return () => dialog?.close()
  })
  async function load(start: number) {
    try {
      info = await compute<Info>({ op: 'info', input: number, offset: start })
      offset = start
    } catch (e) {
      error = (e as Error).message
    }
  }
  $: if ($online)
    void call('stats.detail', { number })
      .then((v) => (detail = v))
      .catch(() => {})
</script>

<dialog bind:this={dialog} aria-labelledby="numTitle" on:close={() => modalNumber.set('')}>
  <div class="stack">
    <div class="spread">
      <b class="muted">素数図鑑 {info?.index ? 'No.' + info.index : ''}</b>
      <button class="bare" aria-label="閉じる" on:click={() => dialog.close()}>
        <X size={24} />
      </button>
    </div>
    <div class="row">
      <h2 class="number" id="numTitle" class:accent={info?.prime}>{number}</h2>
      {#if info}<strong>
          {info.prime
            ? info.probable
              ? '確率的素数'
              : '素数'
            : number === '0' || number === '1'
              ? '素数でも合成数でもありません'
              : '合成数'}
        </strong>{/if}
    </div>
    {#if error}<p class="error">{error}</p>
    {:else if info}
      {#if info.tags.length}<div class="row">
          {#each info.tags as tag}<span class="tag">{tag}</span>{/each}
        </div>{/if}
      {#if detail?.first}<small>新種発見　{detail.first.name}</small>{/if}
      <section class="stack">
        <h3>札での作り方　{info.total}通り</h3>
        {#each info.recipes as recipe}
          <div class="row">
            {#each recipe as card}<Card {card} size={36} />{/each}
            {#if detail?.personal.some((e: any) => e.cards === recipe && e.kind === 'play')}<b
                class="accent"
              >
                達成
              </b>{/if}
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
    {#if detail}
      <div class="tabs">
        <button class:active={!showSite} on:click={() => (showSite = false)}>
          自分の記録
        </button><button class:active={showSite} on:click={() => (showSite = true)}>
          公開対局
        </button>
      </div>
      {#each showSite ? detail.site : detail.personal as entry}
        <div class="spread">
          <div>
            <b>{showSite ? entry.user?.name || 'プレイヤー' : labels[entry.kind] || entry.kind}</b>
            {#if entry.hnp}<span class="tag">HNP</span>{/if}
            {#if entry.discovery}<span class="tag">新種発見</span>{/if}
            <br /><small class="muted">
              {dateText(entry.at)}　{entry.cards || ''}
              {entry.opponents?.join('・') || ''}
            </small>
          </div>
          {#if entry.link}<a href={'#' + entry.link} on:click={() => dialog.close()}>開く</a>{/if}
        </div>
      {:else}<p class="muted">まだ記録がありません。</p>{/each}
    {/if}
    <a href={'#/math/lookup/' + number} on:click={() => dialog.close()}>素数判定で詳しく調べる</a>
  </div>
</dialog>

<style>
  dialog {
    width: 560px;
  }
  h2 {
    font-size: var(--xxl);
  }
</style>
