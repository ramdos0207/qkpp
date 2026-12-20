<script lang="ts">
  import { numberInfo, prefs } from '../app'
  import { primePages } from '../destinations'
  import { label } from '../numbers/notation'
  import { cardRanks, endings, primeRows, type PrimeCollection } from './primeCharts'

  export let collection: PrimeCollection
  export let subject: string

  let count = collection.cards
  let places: number = count
  let section = ''
  let limit = 60
  $: numeric = $prefs.notation === 'numbers'
  $: ({ cards, recipes, played, missing, total, collected, percent } = collection)
  $: remaining = new Set(missing)
  $: plain = count === places
  $: rows = count === 2 ? [] : primeRows(recipes, count, places)
  // Each of these charts has more than 700 plays.
  $: sections =
    count === 4 && places <= 6
      ? [...new Set(rows.map((row) => (plain ? row.key[0] : row.key)))]
      : []
  $: selected = section || sections[0]
  $: visible = selected ? rows.filter((row) => row.key.startsWith(selected)) : rows

  function showDigits(length: number) {
    places = length
    section = ''
  }

  function notation(recipe: string, numeric: boolean) {
    return numeric ? Array.from(recipe, (rank) => label(rank, true)).join('・') : recipe
  }
</script>

{#snippet cell(recipe: string, number: string, text = number, column?: number)}
  {@const done = !remaining.has(number)}
  {@const exact = done && played.get(number)?.includes(recipe)}
  {@const other = done && !exact}
  {@const status = exact ? 'この並びで達成' : other ? '別の並びで達成' : '未達成'}
  {@const spelling =
    recipe.length > 2 ? text : Array.from(recipe, (rank) => label(rank, numeric)).join('と')}
  <button
    class="num"
    class:exact
    class:other
    style:grid-column={column}
    title={recipe.length > 2 ? number : undefined}
    aria-label={(spelling === number ? '' : spelling + (column ? 'を付けて' : 'で')) +
      number +
      ' ' +
      status}
    on:click={() => numberInfo(number, subject)}
  >
    {text}
    {#if recipe.length === 1 && spelling !== number}（{spelling}）{/if}
  </button>
{/snippet}

<div class="prime-view">
  <div class="panel stack">
    <div>
      <div class="spread">
        <h3>集めた素数</h3>
        <b class="num">{percent}%（{collected}/{total}）</b>
      </div>
      <progress aria-label="数の種類" max={total} value={collected}></progress>
    </div>
    <small>
      ジョーカーを使わずに{cards}枚以下で出した素数を数えます。113は{label('A', numeric)}・{label(
        'K',
        numeric,
      )}と{label('J', numeric)}・3のどちらで出しても1種類です。
    </small>
  </div>
  <div class="chart stack">
    <small class="row legend">
      <span class="exact">この並びで達成</span>
      <span class="other">別の並びで達成</span>
      <span>未達成</span>
    </small>
    <h3>1枚で出せる素数</h3>
    <div class="row singles">
      {#each cardRanks as rank}
        {@const number = recipes.get(rank)}
        {#if number}{@render cell(rank, number)}{/if}
      {/each}
    </div>
    {#if cards === 2}
      <h3>2枚で出せる素数</h3>
    {:else}
      <div class="tabs" role="group" aria-label="早見表の枚数">
        {#each primePages as { cards: size }}
          {#if size <= cards}
            <button
              class:active={size === count}
              aria-pressed={size === count}
              on:click={() => {
                count = size
                showDigits(size)
              }}
            >
              {size}枚
            </button>
          {/if}
        {/each}
      </div>
    {/if}
    {#if count === 2}
      <small>左の札から上の札へ読みます。</small>
      <div class="scroll">
        <table aria-label="先頭と末尾の札で引く素数の早見表">
          <thead>
            <tr>
              <th scope="col" aria-label="1枚目"><span>1枚目</span></th>
              {#each endings as last}
                <th scope="col" class="num">{label(last, numeric)}</th>
              {/each}
            </tr>
          </thead>
          <tbody>
            {#each cardRanks as rank}
              <tr>
                <th scope="row" class="num">{label(rank, numeric)}</th>
                {#each endings as last}
                  {@const recipe = rank + last}
                  {@const number = recipes.get(recipe)}
                  <td>
                    {#if number}
                      {@render cell(recipe, number)}
                    {:else}<span class="muted" aria-label="合成数">–</span>{/if}
                  </td>
                {/each}
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {:else}
      <div class="row choices" role="group" aria-label="十進数の桁数">
        {#each Array.from({ length: count + 1 }, (_, i) => count + i) as length}
          <button aria-pressed={places === length} on:click={() => showDigits(length)}>
            {length}桁
          </button>
        {/each}
      </div>
      {#if sections.length}
        <div
          class="row choices"
          class:prefixes={plain}
          role="group"
          aria-label={plain ? '先頭の数字' : '絵札の組み合わせ'}
        >
          <small>{plain ? '先頭' : '絵札'}</small>
          {#each sections as key}
            <button aria-pressed={selected === key} on:click={() => (section = key)}>
              {plain ? key : notation(key, numeric)}
            </button>
          {/each}
        </div>
      {/if}
      <small class="muted">
        {plain ? '左の数に右の数字を1つ付けます。' : '絵札の組み合わせごとに札の並びを示します。'}
      </small>
      <div class="groups" class:plain role="group" aria-label={count + '枚' + places + '桁の素数'}>
        {#each visible as { key, items }}
          <div class="group">
            <b class="num">{plain ? key : notation(key, numeric)}:</b>
            <div class="values">
              {#each items as { recipe, number }}
                {#if plain}
                  {@const last = number.slice(-1)}
                  {@render cell(recipe, number, last, '1379'.indexOf(last) + 1)}
                {:else}
                  {@render cell(recipe, number, notation(recipe, numeric))}
                {/if}
              {/each}
            </div>
          </div>
        {/each}
      </div>
    {/if}
  </div>
  <section class="stack" aria-label="未達成の素数">
    <h3>未達成の素数（{missing.length}種類）</h3>
    <div class="row">
      {#each missing.slice(0, limit) as n}
        <button class="num" on:click={() => numberInfo(n, subject)}>{n}</button>
      {:else}
        <p>すべての素数を達成しました。</p>
      {/each}
    </div>
    {#if missing.length > limit}
      <button on:click={() => (limit += 60)}>さらに表示（残り{missing.length - limit}種類）</button>
    {/if}
    <small class="muted">
      図鑑では登録者が素数大富豪系の公式プリセットを既定のルールで遊んだ対局を集計します。{#if cards === 2}実績「2枚の達人」にはルールを調整した対局も含みます。{/if}
    </small>
  </section>
</div>

<style>
  .prime-view {
    display: grid;
    grid-template-columns: minmax(0, 1.2fr) minmax(0, 1fr);
    grid-template-rows: auto 1fr;
    align-items: start;
    gap: 24px 32px;
  }
  .chart {
    grid-area: 1 / 1 / 3;
  }
  .legend span {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: var(--sm);
  }
  .choices {
    gap: 4px;
  }
  .choices button {
    min-height: 36px;
    min-width: 32px;
    padding: 4px 8px;
  }
  .prefixes button {
    flex: 1;
    min-width: 24px;
    max-width: 44px;
    padding-inline: 4px;
  }
  .choices button[aria-pressed='true'] {
    border-color: var(--accent);
    color: var(--accent);
    background: var(--subtle);
  }
  .groups {
    display: grid;
    grid-template-columns: max-content minmax(0, 1fr);
    column-gap: 8px;
    font-size: var(--sm);
  }
  .group {
    display: grid;
    grid-template-columns: subgrid;
    grid-column: span 2;
    align-items: baseline;
    border-bottom: 2px solid var(--line);
    padding-block: 4px;
  }
  .values {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .chart .groups button.num {
    min-height: 28px;
    padding: 4px 8px;
  }
  .plain {
    grid-template-columns: repeat(auto-fill, minmax(min(100%, calc(3.5ch + 112px)), 1fr));
    column-gap: 16px;
  }
  .plain .group {
    grid-template-columns: auto 1fr;
    grid-column: auto;
    align-items: center;
    gap: 4px;
  }
  .plain .values {
    display: grid;
    grid-template-columns: repeat(4, minmax(24px, 1fr));
  }
  .chart .plain button.num {
    padding: 0;
  }
  .scroll {
    scroll-padding-inline-start: 3em;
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
    white-space: nowrap;
  }
  th:first-child {
    position: sticky;
    left: 0;
    z-index: 1;
    background: var(--bg);
  }
  .legend span::before {
    content: '';
    width: 16px;
    height: 16px;
    border: 2px solid transparent;
    border-radius: var(--radius);
  }
  .legend span::before,
  .chart button.num {
    border-color: transparent;
    background: var(--surface);
  }
  .chart button.num {
    font-weight: 400;
    min-height: 40px;
  }
  .chart .singles button {
    flex: 1;
    min-width: max-content;
    padding: 4px 8px;
  }
  td button {
    width: 100%;
    padding: 4px;
  }
  .legend span.exact::before,
  .chart button.exact:enabled {
    background: var(--accent-fill);
    border-color: var(--accent);
    color: var(--on-accent);
    font-weight: 700;
  }
  .legend span.other::before,
  .chart button.other {
    color: var(--accent);
    background: var(--bg);
    border: 2px dashed var(--accent);
    font-weight: 700;
  }
  progress {
    width: 100%;
    accent-color: var(--accent);
    height: 8px;
  }
  @media (max-width: 767px) {
    .prime-view {
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: auto;
    }
    .chart {
      grid-area: auto;
    }
    table {
      min-width: 21em;
    }
    th {
      padding: 4px 0;
    }
    th:first-child span {
      display: none;
    }
    td {
      padding: 4px 0 4px 4px;
    }
    td button {
      padding: 4px 0;
    }
  }
</style>
