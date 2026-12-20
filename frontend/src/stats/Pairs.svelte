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
  function prime(recipe: string) {
    const number = digits(recipe)
    return primes.has(number) ? { number, recipe } : undefined
  }
  const singles = firsts.map(prime).filter((item) => item !== undefined)
  const matrix = firsts.map((first) => ({
    first,
    cells: lasts.map((last) => prime(first + last)),
  }))
  const recipes = [
    ...singles,
    ...matrix.flatMap((r) => r.cells.filter((cell) => cell !== undefined)),
  ]
  let selected = ''
  $: numeric = $prefs.notation === 'numbers'
  $: missing = new Set(book.missing)
  // Choose just one spelling per missing value, including when filtering by a rank.
  $: remaining = book.missing
    .map((n) => recipes.find(({ number, recipe }) => number === n && recipe.includes(selected)))
    .filter((item) => item !== undefined)
</script>

{#snippet cell(item: { number: string; recipe: string })}
  {@const done = !missing.has(item.number)}
  {@const spelling = Array.from(item.recipe, (rank) => label(rank, numeric)).join('と')}
  <button
    class="num"
    class:done
    aria-label={(spelling === item.number ? '' : spelling + 'で') +
      item.number +
      (done ? ' 達成' : ' 未達成')}
    on:click={() => numberInfo(item.number, subject)}
  >
    {item.number}
    {#if item.recipe.length === 1 && spelling !== item.number}（{spelling}）{/if}
  </button>
{/snippet}

<div class="pair-view">
  <div class="panel stack">
    <div>
      <div class="spread">
        <h3>集めた素数</h3>
        <b class="num">{book.total - missing.size} / {book.total}</b>
      </div>
      <progress aria-label="数の種類" max={book.total} value={book.total - missing.size}></progress>
    </div>
    <small>
      ジョーカーを使わずに1枚か2枚で出した素数を数えます。113は{label('A', numeric)}・{label(
        'K',
        numeric,
      )}と{label('J', numeric)}・3のどちらで出しても1種類です。
    </small>
  </div>
  <div class="chart stack">
    <h3>1枚で出せる素数</h3>
    <div class="row">
      {#each singles as item}
        {@render cell(item)}
      {/each}
    </div>
    <h3>2枚で出せる素数</h3>
    <small>左の札から上の札へ読みます。太枠は達成済みの素数です。</small>
    <div class="scroll">
      <table aria-label="先頭と末尾の札で引く素数の早見表">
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
                    {@render cell(item)}
                  {:else}<span class="muted" aria-label="合成数">–</span>{/if}
                </td>
              {/each}
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  </div>
  <section class="stack" aria-label="未達成の素数">
    <div class="spread">
      <h3>未達成の素数（{remaining.length}種類）</h3>
      <select aria-label="使う札で絞り込み" bind:value={selected}>
        <option value="">すべての札</option>
        {#each firsts as rank}
          <option value={rank}>{label(rank, numeric)}を含む</option>
        {/each}
      </select>
    </div>
    <DrillRange tokens={remaining.map((r) => r.recipe)} name="未達成の素数" />
    <div class="row">
      {#each remaining as item}
        <button class="num" on:click={() => numberInfo(item.number, subject)}>
          {item.number}
        </button>
      {:else}
        <p>
          {selected ? 'この札で作れる素数はすべて達成しました。' : 'すべての素数を達成しました。'}
        </p>
      {/each}
    </div>
    <small class="muted">
      図鑑では登録者が素数大富豪系の公式プリセットを既定のルールで遊んだ対局を集計します。実績「2枚の達人」にはルールを調整した対局も含みます。
    </small>
    {#if features.learn}<div><a href="#/learn/drill">素数の暗記練習へ</a></div>{/if}
  </section>
</div>

<style>
  .pair-view {
    display: grid;
    grid-template-columns: 1.2fr 1fr;
    grid-template-rows: auto 1fr;
    align-items: start;
    gap: 24px 32px;
  }
  .chart {
    grid-area: 1 / 1 / 3;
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
  .chart button {
    font-weight: 400;
    font-size: var(--sm);
    min-height: 40px;
    border-color: transparent;
    background: var(--surface);
    color: var(--text);
  }
  .chart .row button {
    flex: 1;
    min-width: max-content;
    padding: 4px 8px;
  }
  td button {
    width: 100%;
    padding: 4px 0;
  }
  .chart button.done {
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
      grid-template-rows: auto;
    }
    .chart {
      grid-area: auto;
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
