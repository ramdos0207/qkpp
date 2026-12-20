<script lang="ts">
  import { route, me, numberInfo, dateText, toast } from '../app'
  import { features } from '../features'
  import DrillRange from '../numbers/DrillRange.svelte'
  import { shortToken } from '../numbers/drill-range'
  import { verdict } from '../numbers/notation'
  import { query } from '../query'
  import { numeric, sources, type Book } from './model'
  import Sky from './Sky.svelte'
  import Pairs from './Pairs.svelte'
  import { Search } from 'lucide-svelte'

  export let sky = false
  export let pairs = false
  let scope = 'me'
  let filter = 'all'
  let search = ''
  let order = 'latest'
  let size = 0
  let cards = 0
  let noHnp = false
  let limit = 36
  $: handle = $route[2] || ''
  $: request = query<Book>('stats.book', { scope, handle: scope === 'all' ? '' : handle })
  $: book = $request.data
  $: own = scope === 'me' && (!handle || handle === $me.handle)
  $: subject = scope === 'all' ? '*' : own ? '' : handle
  $: suffix = handle ? '/' + handle : ''
  $: if (!own && filter === 'studied') filter = 'all'
  $: if (book && size && !book.entries.some((e) => e.number.length === size)) size = 0
  $: if (book && cards && !book.entries.some((e) => e.recipes.some((t) => t.length === cards)))
    cards = 0
  $: if (
    scope === 'all' &&
    !['all', 'primes', 'composites', 'hnp', 'discoveries', 'play', 'miss'].includes(filter)
  )
    filter = 'all'
  $: digits = search.normalize('NFKC').trim()
  $: found = book?.entries.filter((e) => e.hnp).length || 0
  $: visible = (sky ? [] : book?.entries || [])
    .filter((e) => {
      if (!e.number.includes(digits)) return false
      if (size && e.number.length !== size) return false
      if (cards && !e.recipes.some((t) => t.length === cards)) return false
      if (noHnp && e.hnp) return false
      switch (filter) {
        case 'all':
          return true
        case 'discoveries':
          return e.discovery
        case 'hnp':
          return e.hnp
        case 'primes':
          return e.prime
        case 'composites':
          return verdict(e.number, e.prime) === '合成数'
        case 'missed':
          return e.prime && e.kinds.includes('seen') && !e.kinds.includes('play')
        case 'studied':
          return e.prime && e.kinds.includes('learn') && !e.kinds.includes('play')
        default:
          return e.kinds.includes(filter)
      }
    })
    .sort((a, b) =>
      order === 'largest'
        ? numeric(b.number, a.number)
        : order === 'smallest'
          ? numeric(a.number, b.number)
          : order === 'frequent'
            ? b.count - a.count
            : b.last - a.last,
    )
  $: targets = visible
    .filter((e) => e.number.length <= 16 && e.number !== '1' && e.number !== '0')
    .slice(0, 200)
    .map((e) => shortToken(e.number))
    .filter(Boolean)
  function find() {
    if (!/^(0|[1-9][0-9]{0,511})$/.test(digits)) {
      toast('0以上の整数を512桁以内で入力してください。', true)
      return
    }
    numberInfo(digits, subject)
  }
</script>

<div class="page" class:night={sky}>
  {#if !sky}
    <div class="spread">
      <h2>
        {scope === 'all' ? 'サイト全体' : own ? '自分' : (book?.owner.name || '') + 'さん'}の{pairs
          ? '2枚素数'
          : '図鑑'}
      </h2>
      <div class="row">
        <select aria-label="図鑑の範囲" bind:value={scope}>
          <option value="me">{!handle || handle === $me.handle ? '自分' : '個人'}</option>
          <option value="all">サイト全体</option>
        </select>
        {#if pairs}<a class="button" href={'#/stats/book' + suffix}>図鑑</a>{/if}
        {#if !pairs}<a class="button" href={'#/stats/pairs' + suffix}>2枚素数表</a>{/if}
        <a class="button" href={'#/stats/sky' + suffix}>夜空ビュー</a>
      </div>
    </div>
  {/if}
  {#if sky}
    <Sky
      {subject}
      {book}
      error={$request.error}
      bind:scope
      individual={!handle || handle === $me.handle ? '自分' : '@' + handle}
    />
  {:else if $request.error}
    <p class="error">{$request.error}</p>
  {:else if book}
    {#if pairs}
      <Pairs {book} {subject} />
    {:else}
      <div class="panel overview">
        <div>
          <small>{scope === 'all' ? '発見された素数' : 'HNP'}</small><b class="num">
            {found}<small> 種類</small>
          </b>
        </div>
        <div>
          <small>新種発見</small><b class="num">
            {book.entries.filter((e) => e.discovery).length}<small> 種類</small>
          </b>
        </div>
        <div>
          <small>2枚素数の達成率</small>
          <b class="num">
            {Math.floor(((book.total - book.missing.length) * 100) / book.total)}%
            <small>（{book.total - book.missing.length}/{book.total}）</small>
          </b>
          <progress
            aria-label="2枚素数の達成率"
            max={book.total}
            value={book.total - book.missing.length}
          ></progress>
        </div>
      </div>
      {#if $me.guest && own}
        <div class="row">
          <small>今日の記録はアカウントに引き継げます。</small><a href="#/user/register">
            登録する
          </a>
        </div>
      {/if}
      <details>
        <summary>未達成の2枚素数（{book.missing.length}種類）</summary>
        <p class="muted">
          ジョーカーなしで2枚の札から作れる素数です。登録後、素数大富豪系の公式プリセットを既定のルールで使って初めて出した素数はHNP、サイト初なら新種発見になります。bot戦も対象です。ルールを調整した卓や自作卓の記録は自己申告として扱います。
        </p>
        <div class="row">
          {#each book.missing as n}<button class="num" on:click={() => numberInfo(n, subject)}>
              {n}
            </button>{/each}
        </div>
      </details>
      <div class="filters">
        <form class="row" on:submit|preventDefault={find}>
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
          <option value="hnp">HNP</option><option value="discoveries">新種発見</option>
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
      <details>
        <summary>
          桁数・出した枚数で絞り込み　{visible.length}件{size ? '　' + size + '桁' : ''}{cards
            ? '　' + cards + '枚'
            : ''}{noHnp ? '　HNPを除く' : ''}
        </summary>
        <div class="row">
          <label class="field">
            十進数の桁数
            <select bind:value={size}>
              <option value={0}>すべて</option>
              {#each [...new Set(book.entries.map((e) => e.number.length))].sort((a, b) => a - b) as n}
                <option value={n}>{n}桁</option>
              {/each}
            </select>
          </label>
          <label class="field">
            実戦で出した枚数
            <select bind:value={cards}>
              <option value={0}>すべて</option>
              {#each [...new Set(book.entries.flatMap( (e) => e.recipes.map((t) => t.length) ))].sort((a, b) => a - b) as n}
                <option value={n}>{n}枚</option>
              {/each}
            </select>
          </label>
          <label class="check"><input type="checkbox" bind:checked={noHnp} />HNPを除く</label>
          <button
            on:click={() => {
              size = cards = 0
              noHnp = false
              search = ''
              filter = 'all'
            }}
          >
            絞り込みを解除
          </button>
        </div>
      </details>
      {#if visible.length}
        <DrillRange tokens={targets} name="図鑑の検索結果" />
        {#if features.learn && targets.length && targets.length < visible.length}
          <small>暗記練習には2以上16桁以内の数を上から200件まで使えます。</small>
        {/if}
        <div class="grid">
          {#each visible.slice(0, limit) as e (e.number)}
            <button class="item stack" on:click={() => numberInfo(e.number, subject)}>
              <div class="spread">
                <span class:accent={e.prime}>{verdict(e.number, e.prime)}</span>
                {#if e.discovery}<b class="status-dot">新種発見</b>{:else if e.hnp}<span
                    class="tag hnp"
                  >
                    HNP
                  </span>{/if}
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
        {#if visible.length > limit}<div>
            <button on:click={() => (limit += 36)}>
              さらに表示（残り{visible.length - limit}件）
            </button>
          </div>{/if}
      {:else}
        <div class="panel empty">
          {#if search || filter !== 'all'}<p>該当する数はありません。</p>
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
    display: grid;
    grid-template-columns: 1fr 1fr 1.4fr;
    gap: 16px;
  }
  .overview > div {
    display: grid;
    align-content: start;
    gap: 4px;
  }
  .overview b {
    font-size: var(--xl);
  }
  progress {
    width: 100%;
    accent-color: var(--accent);
    height: 8px;
  }
  details p {
    margin-block: 12px;
    font-size: var(--sm);
  }
  .filters {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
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
  .hnp {
    color: var(--accent);
    background: var(--subtle);
  }
  .empty .row {
    justify-content: center;
    margin-top: 16px;
  }
  @media (max-width: 767px) {
    .overview {
      grid-template-columns: 1fr 1fr;
    }
    .overview > div:last-child {
      grid-column: span 2;
    }
    .filters select {
      flex: 1;
      min-width: 0;
    }
  }
</style>
