<script lang="ts">
  import { route, me, numberInfo, dateText, toast } from '../app'
  import { verdict } from '../numbers/notation'
  import { query } from '../query'
  import { sources, type Book, type BookPage, type SkyBook } from './model'
  import Pager from '../Pager.svelte'
  import Sky from './Sky.svelte'
  import { legacyPrimeCharts } from '../destinations'
  import { primeCollections, type PrimeCollection } from './primeCharts'
  import PrimeChart from './PrimeChart.svelte'
  import { ChevronRight, Search } from '@lucide/svelte'

  interface Props {
    sky?: boolean
  }

  let { sky = false }: Props = $props()
  let scope = $state('me')
  let filter = $state('all')
  let search = $state('')
  let order = $state('latest')
  let size = $state(0)
  let cards = $state(0)
  let excludePlayedPrimes = $state(false)
  const limit = 36
  let page = $state(0)
  function resetPage(..._inputs: unknown[]) {
    page = 0
  }
  let matched = $state(0)
  function find() {
    if (!/^(0|[1-9][0-9]{0,511})$/.test(digits)) {
      toast('0以上の整数を512桁以内で入力してください。', true)
      return
    }
    numberInfo(digits, subject)
  }
  let maxCards = $derived($route[1] === 'primes' ? 2 : legacyPrimeCharts.get('stats/' + $route[1]))
  const handle = $derived($route[2] || '')
  const subjectParams = $derived({ scope, handle: scope === 'all' ? '' : handle })
  const request = $derived(query<Book>('stats.book', { ...subjectParams, view: 'summary' }, !sky))
  const night = $derived(query<SkyBook>('stats.book', { ...subjectParams, view: 'sky' }, sky))
  const book = $derived($request.data)
  const collections = $derived(book && !sky ? primeCollections(book) : [])
  const collection = $derived(collections.find((c) => c.cards === maxCards))
  const own = $derived(scope === 'me' && (!handle || handle === $me.handle))
  const subject = $derived(scope === 'all' ? '*' : own ? '' : handle)
  const suffix = $derived(handle ? '/' + handle : '')
  $effect(() => {
    if (!own && filter === 'studied') filter = 'all'
  })
  $effect(() => {
    if (book && size && !book.sizes.includes(size)) size = 0
  })
  $effect(() => {
    if (book && cards && !book.cards.includes(cards)) cards = 0
  })
  $effect(() => {
    if (
      scope === 'all' &&
      !['all', 'primes', 'composites', 'hnp', 'discoveries', 'play', 'miss'].includes(filter)
    )
      filter = 'all'
  })
  const digits = $derived(search.normalize('NFKC').trim())
  const playedPrimesLabel = $derived(scope === 'all' ? '発見された素数' : '実戦で出した素数')
  const options = $derived({
    digits,
    size,
    cards,
    excludePlayed: excludePlayedPrimes,
    kind: filter,
    order,
  })
  $effect(() => {
    resetPage(options, subjectParams)
  })
  const filtered = $derived(
    !!(digits || size || cards || excludePlayedPrimes || filter !== 'all' || order !== 'latest'),
  )
  const usePage = $derived(!sky && !maxCards && (filtered || page > 0))
  const results = $derived(
    query<BookPage>(
      'stats.book',
      { ...subjectParams, view: 'page', filter: { ...options, offset: page * limit } },
      usePage,
      digits ? 180 : 0,
    ),
  )
  const current = $derived(usePage ? $results.data : book)
  const visible = $derived(current?.entries ?? [])
  $effect(() => {
    if (current) matched = current.matched
  })
</script>

{#snippet progress(c: PrimeCollection)}
  <span id={'limit-' + c.cards}>{c.cards}枚以下の素数</span>
  <b class="num" id={'progress-' + c.cards}>
    {c.percent}% <small>（{c.collected}/{c.total}）</small>
  </b>
  <progress aria-label={c.cards + '枚以下の素数'} max={c.total} value={c.collected}></progress>
{/snippet}

<div class="page" class:night={sky}>
  {#if !sky}
    <div class="spread">
      {#if maxCards || (scope !== 'all' && !own)}
        <h2>
          {scope === 'all'
            ? 'サイト全体'
            : own
              ? '自分'
              : (book?.owner.name || '') + 'さん'}の{maxCards ? '素数の早見表' : '図鑑'}
        </h2>
      {/if}
      <div class="row">
        <select aria-label="図鑑の範囲" bind:value={scope}>
          <option value="me">{!handle || handle === $me.handle ? '自分' : '個人'}</option>
          <option value="all">サイト全体</option>
        </select>
        {#if maxCards}<a class="button" href={'#/stats/book' + suffix}>図鑑</a>{/if}
      </div>
    </div>
  {/if}
  {#if sky}
    <Sky
      {subject}
      book={$night.data}
      {playedPrimesLabel}
      error={$night.error}
      bind:scope
      individual={!handle || handle === $me.handle ? '自分' : '@' + handle}
    />
  {:else if $request.error}
    <p class="error">{$request.error}</p>
  {:else if book}
    {#if collection}
      <div class="progress-grid" role="group" aria-label="早見表の枚数">
        {#each collections as c}
          <button
            class="progress-item"
            aria-labelledby={'limit-' + c.cards + ' progress-' + c.cards}
            aria-pressed={c.cards === maxCards}
            onclick={() => (maxCards = c.cards)}
          >
            {@render progress(c)}
          </button>
        {/each}
      </div>
      {#key collection.cards}
        <PrimeChart {collection} {subject} />
      {/key}
    {:else}
      <div class="panel overview">
        <div class="totals">
          <div>
            <small>{playedPrimesLabel}</small><b class="num">
              {book.found}<small> 種類</small>
            </b>
          </div>
          <div>
            <small>新種発見</small><b class="num">
              {book.discoveries}<small> 種類</small>
            </b>
          </div>
        </div>
        <a class="button chart-link" href={'#/stats/primes' + suffix}>
          <span class="spread">素数の早見表<ChevronRight size={20} /></span>
          <span class="progress-grid">
            {#each collections as c}
              <span class="progress-item">{@render progress(c)}</span>
            {/each}
          </span>
        </a>
      </div>
      {#if $me.guest && own}
        <div class="row">
          <small>今日の記録はアカウントに引き継げます。</small><a href="#/user/register">
            登録する
          </a>
        </div>
      {/if}
      {#if !own}
        <details>
          <summary>2枚以下の素数（未達成{book.missing.length}種類）</summary>
          <div class="row">
            {#each book.missing as n}
              <button class="num" onclick={() => numberInfo(n, subject)}>{n}</button>
            {/each}
          </div>
        </details>
      {/if}
      <div class="filters">
        <form
          class="row"
          onsubmit={(event) => {
            event.preventDefault()
            find()
          }}
        >
          <input
            bind:value={search}
            inputmode="numeric"
            maxlength="512"
            placeholder="数で絞り込み"
            aria-label="数で絞り込み"
          />
          <button class="icon" title="数のページを開く" aria-label="数のページを開く">
            <Search size={20} />
          </button>
        </form>
        <select aria-label="出会い方" bind:value={filter}>
          <option value="all">すべて</option><option value="primes">素数</option><option
            value="composites"
          >
            合成数
          </option>
          <option value="hnp">{playedPrimesLabel}</option>
          <option value="discoveries">新種発見</option>
          {#if scope !== 'all'}<option value="missed">すれ違った素数</option>{/if}
          {#if scope === 'me' && own}<option value="studied">
              学習済み・実戦で未使用の素数
            </option>{/if}
          {#each Object.entries(sources) as [key, label]}
            {#if scope !== 'all' || ['play', 'miss'].includes(key)}<option value={key}>
                {label}
              </option>{/if}
          {/each}
        </select>
        <select bind:value={order} aria-label="並び順">
          <option value="latest">最近の出会い順</option><option value="largest">
            大きい順
          </option><option value="smallest">小さい順</option><option value="frequent">
            回数順
          </option>
        </select>
      </div>
      <div class="row refine">
        <label class="field">
          十進数の桁数
          <select bind:value={size}>
            <option value={0}>すべて</option>
            {#each book.sizes as n}
              <option value={n}>{n}桁</option>
            {/each}
          </select>
        </label>
        <label class="field">
          実戦で出した枚数
          <select bind:value={cards}>
            <option value={0}>すべて</option>
            {#each book.cards as n}
              <option value={n}>{n}枚</option>
            {/each}
          </select>
        </label>
        <label class="check">
          <input type="checkbox" bind:checked={excludePlayedPrimes} />{playedPrimesLabel}を除く
        </label>
        <button
          onclick={() => {
            size = cards = 0
            excludePlayedPrimes = false
            search = ''
            filter = 'all'
          }}
        >
          絞り込みを解除
        </button>
        <small class="muted num" aria-live="polite">{current ? current.matched + '件' : ''}</small>
      </div>
      <Pager label="図鑑のページ送り" total={matched} size={limit} bind:page />
      {#if $results.error}
        <p class="error">{$results.error}</p>
      {:else if !current}
        <p class="muted" role="status">読み込み中…</p>
      {:else if visible.length}
        <div class="grid">
          {#each visible as e (e.number)}
            <button class="item stack" onclick={() => numberInfo(e.number, subject)}>
              <div class="spread">
                <span class:accent={e.prime}>{verdict(e.number, e.prime)}</span>
                {#if e.discovery}<b class="status-dot">新種発見</b>
                {:else if e.hnp}<span class="tag played">実戦で出した</span>{/if}
              </div>
              <strong class:accent={e.prime} class="number">{e.number}</strong>
              <div class="spread">
                <small>{e.kinds.map((k) => sources[k]).join('・')}</small>
                <small class="muted num">{e.count}回</small>
              </div>
              <small class="muted">{dateText(e.last)}</small>
            </button>
          {/each}
        </div>
      {:else}
        <div class="panel empty">
          {#if filtered}<p>該当する数はありません。</p>
          {:else}<p>記録はまだありません。対局や学習、素数判定で出会った数が並びます。</p>
            <div class="row"><a href="#/play">対局ロビー</a><a href="#/math">素数判定</a></div>
          {/if}
        </div>
      {/if}
    {/if}
  {:else}<p class="empty">読み込み中…</p>{/if}
</div>

<style>
  .night {
    flex: 1;
  }
  .overview {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 16px;
  }
  .totals {
    display: flex;
    flex-wrap: wrap;
    flex: 1 1 auto;
    gap: 16px;
  }
  .totals > div {
    display: grid;
    flex: 1 1 auto;
    min-width: 0;
    gap: 4px;
  }
  .totals .num {
    white-space: normal;
  }
  .overview .chart-link {
    display: grid;
    flex: 3 1 40rem;
    grid-template-columns: minmax(0, 1fr);
    color: var(--accent);
    padding: 12px;
  }
  .progress-grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 16px;
    min-width: 0;
  }
  .progress-item {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 4px;
    color: var(--text);
    text-align: left;
  }
  .progress-item[aria-pressed='true'] {
    border-color: var(--accent);
    background: var(--subtle);
    color: var(--accent);
  }
  .progress-item b {
    font-size: var(--xl);
    white-space: normal;
  }
  .progress-item small {
    white-space: nowrap;
  }
  .overview b {
    font-size: var(--xl);
  }
  progress {
    width: 100%;
    accent-color: var(--accent);
    height: 8px;
  }
  details .row {
    margin-top: 12px;
  }
  .filters {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .refine {
    align-items: end;
    gap: 12px;
  }
  .refine small {
    margin-left: auto;
    line-height: 44px;
  }
  select {
    width: auto;
    max-width: 100%;
  }
  form {
    flex: 1;
    flex-wrap: nowrap;
    min-width: min(256px, 100%);
  }
  form input {
    flex: 1;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(232px, 100%), 1fr));
    gap: 12px;
  }
  .item.stack {
    align-items: stretch;
    justify-content: flex-start;
    gap: 8px;
    padding: 16px;
    min-width: 0;
    text-align: left;
  }
  strong.number {
    font-size: var(--xl);
    word-break: break-all;
    line-height: 1.4;
  }
  small {
    font-weight: 400;
  }
  .played {
    color: var(--accent);
    background: var(--subtle);
  }
  .empty .row {
    justify-content: center;
    margin-top: 16px;
  }
  @media (max-width: 767px) {
    .progress-grid {
      grid-template-columns: 1fr;
      gap: 8px;
    }
    .progress-item {
      grid-template-columns: 1fr auto;
      align-items: center;
      column-gap: 8px;
    }
    .progress-item b {
      font-size: var(--md);
    }
    .progress-item progress {
      grid-column: 1 / -1;
    }
    form {
      flex-basis: 100%;
    }
    .filters select {
      flex: 1 1 auto;
      padding-inline: 8px;
    }
    .refine .field {
      flex: 1 1 auto;
    }
  }
</style>
