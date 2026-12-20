<script lang="ts">
  import { features } from '../features'
  import { numberInfo, prefs } from '../app'
  import { digits, label, ranks } from '../numbers/notation'
  import { ulam, type Book } from './model'
  import DrillRange from '../numbers/DrillRange.svelte'
  export let book: Book
  export let subject: string
  // 13 joined to 13 gives 1313. Reuse the spiral's sieve through 37².
  const primes = new Set(ulam(37).map((p) => p.n))
  const firsts = Array.from(ranks.slice(0, 13))
  const lasts = Array.from('A379JK')
  const matrix = firsts.map((first) => ({
    first,
    cells: lasts.map((last) => {
      const number = digits(first + last)
      return primes.has(number) ? { number, recipe: first + last, last } : undefined
    }),
  }))
  const recipes = matrix.flatMap((r) => r.cells.filter((cell) => cell !== undefined))
  const values = new Set(recipes.map(({ number }) => number))
  let selected = ''
  $: numeric = $prefs.notation === 'numbers'
  $: missing = new Set(book.missing)
  $: achieved = new Set(
    book.entries
      .filter((e) => values.has(e.number) && !missing.has(e.number))
      .flatMap((e) => e.recipes.filter((s) => s.length === 2 && digits(s) === e.number)),
  )
  $: remaining = recipes.filter(
    ({ recipe }) => !achieved.has(recipe) && (!selected || recipe.includes(selected)),
  )
</script>

<div class="pair-view">
  <div class="stack">
    <h3>2枚素数の早見表</h3>
    <small>左の札から上の札へ読みます。太枠は出した並びです。</small>
    <div class="scroll">
      <table aria-label="先頭と末尾の札で引く2枚素数">
        <thead>
          <tr>
            <th scope="col" aria-label="先頭の札">先頭</th>
            {#each lasts as last}
              <th scope="col" class="num">{label(last, numeric)}</th>
            {/each}
          </tr>
        </thead>
        <tbody>
          {#each matrix as row}
            <tr>
              <th scope="row" class="num">{label(row.first, numeric)}</th>
              {#each row.cells as item}
                <td>
                  {#if item}
                    {@const done = achieved.has(item.recipe)}
                    <button
                      class="num"
                      class:done
                      aria-label={label(row.first, numeric) +
                        'と' +
                        label(item.last, numeric) +
                        'で' +
                        item.number +
                        (done ? ' 達成' : ' 未達成')}
                      on:click={() => numberInfo(item.number, subject)}
                    >
                      {item.number}
                    </button>
                  {:else}<span class="muted" aria-label="合成数">–</span>{/if}
                </td>
              {/each}
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  </div>
  <div class="stack">
    <div class="panel stack">
      <h3>集めた2枚素数</h3>
      <div>
        <div class="spread">
          <b>数の種類</b><span class="num">{book.total - missing.size} / {book.total}</span>
        </div>
        <progress aria-label="数の種類" max={book.total} value={book.total - missing.size}
        ></progress>
      </div>
      <div>
        <div class="spread">
          <b>札の並び</b><span class="num">{achieved.size} / {recipes.length}</span>
        </div>
        <progress aria-label="札の並び" max={recipes.length} value={achieved.size}></progress>
      </div>
      <small>
        113は{label('A', numeric)}・{label('K', numeric)}と{label(
          'J',
          numeric,
        )}・3の2通りです。「2枚の達人」はこの表の数に2、3、5、7を加えた42種類が対象です。
        ルールを調整した対局も実績に含みます。
      </small>
    </div>
    <div class="spread">
      <h3>まだ出していない並び</h3>
      <select aria-label="使う札で絞り込み" bind:value={selected}>
        <option value="">すべての札</option>
        {#each firsts as rank}
          <option value={rank}>{label(rank, numeric)}を含む</option>
        {/each}
      </select>
    </div>
    <DrillRange tokens={remaining.map((r) => r.recipe)} name="2枚素数の未使用の並び" />
    <div class="row">
      {#each remaining as item}
        <button class="num" on:click={() => numberInfo(item.number, subject)}>
          {label(item.recipe[0], numeric)}・{label(item.last, numeric)}
        </button>
      {:else}
        <p>{selected ? 'この札を使う並びはすべて出しました。' : 'すべての並びを出しました。'}</p>
      {/each}
    </div>
    <small class="muted">
      表には、登録者が公式プリセットの既定のルールでジョーカーを使わずに出した2枚素数を集計します。表の並びは10進数です。
    </small>
    {#if features.learn}<div><a href="#/learn/drill">素数の暗記練習へ</a></div>{/if}
  </div>
</div>

<style>
  .pair-view {
    display: grid;
    grid-template-columns: 1.2fr 1fr;
    align-items: start;
    gap: 32px;
  }
  .stack {
    min-width: 0;
  }
  table {
    min-width: 22em;
    text-align: center;
    font-size: var(--sm);
  }
  th,
  td {
    padding: 4px;
  }
  th {
    text-align: center;
  }
  th:first-child {
    position: sticky;
    left: 0;
    z-index: 1;
    background: var(--bg);
  }
  td button {
    width: 100%;
    font-weight: 400;
    font-size: var(--sm);
    min-height: 40px;
    padding: 4px 0;
    border-color: transparent;
    background: var(--surface);
    color: var(--text);
  }
  td button.done {
    color: var(--accent);
    background: var(--bg);
    border-color: var(--accent);
    font-weight: 700;
  }
  progress {
    width: 100%;
    accent-color: var(--accent);
    height: 8px;
  }
  @media (max-width: 767px) {
    .pair-view {
      grid-template-columns: minmax(0, 1fr);
      gap: 24px;
    }
    table {
      min-width: 21em;
    }
    th,
    td {
      padding: 4px 0;
    }
    td button {
      width: calc(100% - 4px);
    }
  }
</style>
