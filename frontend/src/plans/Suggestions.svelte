<script lang="ts">
  import { onDestroy } from 'svelte'
  import { cached, remember } from '../app'
  import { formula } from '../numbers/notation'
  import { notation, type Goal, strength, type Play } from './cover'
  import { find, hints, type Search } from './model'

  export let hand: string
  export let reverse: boolean
  export let choose: (text: string) => void
  export let used: () => void
  export let busy: boolean

  let goal = cached<Goal>('plan.goal', 'quick')
  let limit = cached('plan.limit', 3)
  let factors = cached('plan.factors', true)
  let useX = cached('plan.joker', true)
  let result: Search | undefined
  let i = 0
  let waiting = false
  let error = ''
  let request = 0
  function reset(_key: string) {
    request++
    result = undefined
    i = 0
    waiting = false
    error = ''
  }
  $: reset([hand, reverse, goal, limit, factors, useX].join('/'))
  onDestroy(() => request++)
  $: option = result?.options[i]
  async function search() {
    const id = ++request
    waiting = true
    error = ''
    remember('plan.goal', goal)
    remember('plan.limit', limit)
    remember('plan.factors', factors)
    remember('plan.joker', useX)
    try {
      const res = await find(hand, goal, limit, factors, useX, reverse)
      if (request === id) {
        result = res
        if (res.options.length) used()
      }
    } catch (e) {
      if (request === id) error = (e as Error).message
    } finally {
      if (request === id) waiting = false
    }
  }
  function label(m: Play) {
    if (m.special && m.number === '1729') return '革命'
    const power = strength(m, reverse)
    return power === 3 ? '場流し' : power === 2 ? '強い組' : ''
  }
</script>

<section class="panel stack">
  <div class="spread">
    <h3>残り{hand.length}枚の組み方</h3>
    {#if result}<button class="link" on:click={() => reset('')}>隠す</button>{/if}
  </div>
  <div class="row controls">
    <label class="field">
      優先すること
      <select bind:value={goal}>
        <option value="quick">手数を減らす</option>
        <option value="short">短い数を使う</option>
        <option value="control">場を取り返す</option>
      </select>
    </label>
    <label class="field">
      1組の枚数
      <select bind:value={limit}>
        {#each [1, 2, 3, 4, 5] as n}<option value={n}>{n}枚まで</option>{/each}
      </select>
    </label>
    <button disabled={waiting || busy} on:click={search}>
      {waiting ? '探しています…' : '組み方を探す'}
    </button>
  </div>
  <div class="row">
    <label><input type="checkbox" bind:checked={factors} />合成数出しも探す</label>
    {#if hand.includes('X')}<label>
        <input type="checkbox" bind:checked={useX} />Xを数字にも使う
      </label>{/if}
  </div>
  {#if error}<p role="alert">{error}</p>{/if}
  {#if result}
    <div class="stack" aria-live="polite">
      {#if option}
        <div class="spread">
          <strong>
            {option.plays.length}手{option.extra ? '　残り ' + option.extra : 'で組み切れます'}
          </strong>
          {#if result.options.length > 1}
            <div class="row">
              {#each result.options as _, k}<button aria-pressed={k === i} on:click={() => (i = k)}>
                  案{k + 1}
                </button>{/each}
            </div>
          {/if}
        </div>
        <div class="row">
          {#each option.plays as m}
            <button class="move" disabled={busy} on:click={() => choose(notation(m))}>
              <strong class="num">{formula(m.text)}</strong>
              {#if m.values.length}<small>X = {m.values.join('、')}</small>{/if}
              {#if label(m)}<small>{label(m)}</small>{/if}
            </button>
          {/each}
        </div>
        <p>
          {option.extra ? '残った札を使うため、前の組を戻してみましょう。' : hints(option.plays)}
        </p>
        <small>組を押すと手札で選択します。出す前に並べ替えられます。</small>
      {:else}
        <p>候補がありません。枚数の上限を増やすか、前の組を手札に戻してみましょう。</p>
      {/if}
      <small class="muted">
        {result.candidates}通りの出し方から探索{result.partial
          ? '（上限まで）'
          : ''}。未探索の組み方もあります。
      </small>
    </div>
  {/if}
  <details>
    <summary>組み方の見方</summary>
    <p>
      合成数出しは左辺だけを枚数に数えます。通常はK・QK・KTJ・KTQJ以上、革命中は2・A3・AA3・AA23以下を強い組の目安とします。57とXの1枚出しで場を流せます。
    </p>
    <p>
      出す順番の例は今の大小関係を使います。対戦相手や山札を考慮していないため、実戦で勝てるとは限りません。
    </p>
  </details>
</section>

<style>
  .stack {
    gap: 12px;
  }
  .controls {
    align-items: end;
  }
  .move {
    display: grid;
    justify-items: center;
    gap: 4px;
  }
  .move strong {
    font-size: var(--lg);
  }
  [aria-pressed='true'] {
    border-color: var(--accent);
    color: var(--accent);
  }
  small,
  p,
  label,
  details {
    font-size: var(--sm);
  }
  details p {
    margin-top: 8px;
  }
</style>
