<script lang="ts">
  import { digits, formula, normalize } from './notation'
  import { arrangeHand, arrangeLink } from './arrange'
  import { practiceToken } from './practice'
  import { planLink } from '../plans/model'
  import { download } from './board'
  import { shortToken } from '../stats/goals'
  import GoalAdd from '../stats/GoalAdd.svelte'
  import Card from '../Card.svelte'

  type Move = { number: string; text: string; values: number[]; special: boolean; prime: boolean }
  export let hand: { moves: Move[]; partial: boolean; joker: boolean }
  export let current: string
  export let count: number
  export let openNumber: (n: string) => void
  export let search: (cards: string, count: number) => void

  let filter = 'all'
  let threshold = ''
  let reverse = false
  let saveX = false
  let empty = false
  let order = 'strength'
  let expanded = 32
  let selected = ''
  function remaining(hand: string, text: string) {
    let result = hand.replaceAll('1', 'A')
    for (const card of text.replace(/[=*^]/g, '')) result = result.replace(card, '')
    return result
  }
  $: plays = hand.moves.map((m) => ({ ...m, rest: remaining(current, m.text) }))
  $: value = digits(threshold)
  $: bad = !!value && !/^[1-9][0-9]{0,63}$/.test(value)
  $: limit = value && !bad ? BigInt(value) : undefined
  $: eligible = plays.filter(
    (m) =>
      !bad &&
      (filter === 'all' || (filter === 'prime' ? m.prime : !m.prime)) &&
      (limit === undefined || (reverse ? BigInt(m.number) < limit : BigInt(m.number) > limit)) &&
      (!saveX || !m.values.length) &&
      (!empty || !m.rest.length),
  )
  $: ranked = reverse ? [...eligible].reverse() : eligible
  $: shown = order === 'fewest' ? [...ranked].sort((a, b) => a.rest.length - b.rest.length) : ranked
  $: if (shown) expanded = 32
  $: soloX = hand.joker && !saveX && !bad && filter !== 'prime' && (!empty || current.length === 1)
  $: choice = shown.find((m) => m.number === selected)
  $: plan = planLink([...current], reverse)
  $: tokens = shown
    .slice(0, expanded)
    .map((m) => {
      const lhs = m.text.split('=')[0]
      return lhs.includes('X') ? shortToken(m.number) : practiceToken(lhs)
    })
    .filter(Boolean)
  function reset() {
    threshold = ''
    reverse = false
    saveX = empty = false
    order = 'strength'
    filter = 'all'
    selected = ''
  }
  function save() {
    const lines = [
      'QK++　手札から探す',
      current +
        '　' +
        count +
        '枚出し' +
        (reverse ? '　革命中' : '') +
        (limit !== undefined ? '　場 ' + value : '') +
        (hand.partial ? '　探索を一部で打ち切り' : ''),
      '数\t出し方\tXの値\t残る札',
    ]
    if (soloX) lines.push('X\tX\t\t' + remaining(current, 'X'))
    for (const m of shown) lines.push([m.number, m.text, m.values.join(','), m.rest].join('\t'))
    download(lines.join('\n'), 'QK++ 手札の候補')
  }
</script>

<h2>出せる数 <span class="muted">{shown.length}件{soloX ? ' ＋ X単独' : ''}</span></h2>
<div class="row">
  <span class="number">調べた手札　{current}（{count}枚出し）</span>
  {#if plan}<a href={plan}>組み切りを練習</a>{/if}
</div>
<nav class="tabs" aria-label="出せる数の種類">
  {#each [['all', 'すべて'], ['prime', '素数'], ['other', '合成数・特殊役']] as [key, title]}
    <button class:active={filter === key} on:click={() => (filter = key)}>{title}</button>
  {/each}
</nav>
<div class="stack options">
  <div class="row">
    <label class="field">
      場の数
      <input
        type="text"
        bind:value={threshold}
        maxlength="64"
        placeholder="例　QK（空欄も可）"
        autocapitalize="characters"
        aria-invalid={bad}
      />
    </label>
    <label class="field">
      表示順
      <select bind:value={order}>
        <option value="strength">強い順</option>
        <option value="fewest">残る札が少ない順</option>
      </select>
    </label>
  </div>
  <div class="row">
    <label class="check"><input type="checkbox" bind:checked={reverse} />革命中</label>
    {#if current.includes('X')}<label class="check">
        <input type="checkbox" bind:checked={saveX} />Xを残す
      </label>{/if}
    <label class="check"><input type="checkbox" bind:checked={empty} />上がれる手</label>
    {#if normalize(threshold) || saveX || empty || reverse || order !== 'strength' || filter !== 'all'}<button
        class="link"
        on:click={reset}
      >
        絞り込みを解除
      </button>{/if}
  </div>
  {#if bad}<small class="error" role="alert">
      場の数は64桁までの正の整数か札で指定してください。Xは宣言した値に置き換えてください。
    </small>
  {:else if limit !== undefined}<small>
      場は{count}枚として、{value}より{reverse ? '小さい' : '大きい'}数を表示します。
    </small>{/if}
</div>
{#if hand.partial}<p class="warning">
    探索の上限に達しました。大きい札から見つかった候補を表示しています。
  </p>{/if}
{#if soloX}
  {@const left = remaining(current, 'X')}
  {@const continuation = planLink([...left], reverse)}
  <div>
    <p>ジョーカー1枚でも出せます。出すとすぐに場が流れます。</p>
    {#if continuation}<a href={continuation}>Xを出した後の{left.length}枚を組み切る</a>{/if}
  </div>
{/if}
{#if shown.length}
  <small class="muted">数ごとに1通りの例を表示します。「残り」で手札を確認できます。</small>
  <table>
    <thead><tr><th>数</th><th>出し方</th><th>残り</th></tr></thead>
    <tbody>
      {#each shown.slice(0, expanded) as move}
        <tr>
          <td>
            <button class="link number" on:click={() => openNumber(move.number)}>
              {move.number}
            </button>
          </td>
          <td class="number">
            {formula(move.text)}
            {#if move.special}<span class="tag">
                {move.number === '57' ? '場流し' : '革命'}
              </span>{/if}
            {#if move.values.length}<small>（X = {move.values.join('、')}）</small>{/if}
          </td>
          <td>
            <button
              class="link left"
              aria-label={move.number + 'を出した後の手札'}
              aria-expanded={choice === move}
              on:click={() => (selected = choice === move ? '' : move.number)}
            >
              {move.rest.length}枚
            </button>
          </td>
        </tr>
        {#if choice === move}
          {@const next = move.number === '1729' && move.special ? !reverse : reverse}
          {@const path = planLink([...move.rest], next)}
          {@const left = move.text.split('=')[0]}
          <tr>
            <td colspan="3">
              <div class="stack after">
                {#if move.rest.length}
                  <div class="cards">
                    {#each move.rest as rank}<Card card={rank} size={36} />{/each}
                  </div>
                  <div class="row">
                    {#if path}<a href={path}>残りを組み切る</a>{/if}
                    <button
                      class="link"
                      on:click={() => search(move.rest, Math.min(count, move.rest.length))}
                    >
                      残りで探す
                    </button>
                  </div>
                {:else}<strong>手札をすべて使って上がれます。</strong>{/if}
                {#if arrangeHand(left)}<a href={arrangeLink(left)}>
                    出した{count}枚の並べ替えを練習
                  </a>{/if}
              </div>
            </td>
          </tr>
        {/if}
      {/each}
    </tbody>
  </table>
  {#if expanded < shown.length}<button on:click={() => (expanded += 32)}>続きを表示</button>{/if}
  {#if tokens.length}<GoalAdd tokens={tokens.slice(0, 200)} name="手札から見つけた数" />{/if}
{:else if !bad && !soloX}<p>候補が見つかりません。枚数や手札、条件を変えてください。</p>{/if}
{#if shown.length || soloX}<div><button on:click={save}>候補と残りの札を保存</button></div>{/if}

<style>
  .options,
  .after {
    gap: 8px;
    background: var(--surface);
    padding: 12px;
    border-radius: var(--radius);
  }
  label.field {
    flex: 1;
    min-width: min(100%, 152px);
    font-size: var(--sm);
  }
  .field input,
  select {
    min-width: 0;
    width: 100%;
  }
  label.check {
    font-size: var(--sm);
    white-space: nowrap;
  }
  .cards {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .left {
    white-space: nowrap;
  }
  td,
  th {
    padding: 8px 4px;
  }
  .number {
    overflow-wrap: anywhere;
    min-width: 0;
    max-width: 100%;
  }
  table {
    width: 100%;
    table-layout: fixed;
  }
  th:last-child {
    width: 56px;
  }
  th:first-child {
    width: 34%;
  }
</style>
