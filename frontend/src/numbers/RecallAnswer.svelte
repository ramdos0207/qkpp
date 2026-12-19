<script lang="ts">
  import { features } from '../features'
  import { numberInfo, prefs } from '../app'
  import Card from '../Card.svelte'
  import PracticeAdd from './PracticeAdd.svelte'
  import { digits, formula, label } from './notation'
  import { leftover, type Result } from './recall'
  import { familyLink, withHole } from './families'
  import { arrangeHand, arrangeLink } from './arrange'

  export let result: Result
  export let options: string[]
  const task = result.task
  const choices = Array.from(new Set(result.submitted ? [result.submitted, ...options] : options))
  let selected = choices[0]
  $: left = selected.split('=')[0]
  $: value = digits(left)
  $: rest = leftover(task.hand, selected)
  function name(text: string, numeric: boolean) {
    if (!numeric) return formula(text)
    return text
      .split('=')
      .map((side) =>
        side
          .split('*')
          .map((part) => {
            const [factor, ...levels] = part.split('^')
            return (
              Array.from(factor, (c) => label(c, true)).join('・') +
              (levels.length ? formula('^' + levels.join('^')) : '')
            )
          })
          .join(' × '),
      )
      .join(' = ')
  }
</script>

<section class="stack" aria-label="出せる手">
  <div>
    <h3>コツ</h3>
    <p>{$prefs.notation === 'numbers' ? task.tip.replace(/[ATJQK]/g, digits) : task.tip}</p>
  </div>
  <div>
    <h3>出せる手　{choices.length}例</h3>
    {#if choices.length > 1}
      <small class="muted">並びを選ぶと、使う札と数を確認できます。</small>
    {/if}
  </div>
  {#if choices.length > 1}
    <div class="row">
      {#each choices as choice}
        <button
          class="number"
          class:active={selected === choice}
          aria-pressed={selected === choice}
          on:click={() => (selected = choice)}
        >
          {name(choice, $prefs.notation === 'numbers')}
        </button>
      {/each}
    </div>
  {/if}
  <div class="panel stack">
    <div class="spread">
      <strong class="num value">{formula(digits(selected))}</strong>
      <div class="row">
        {#if selected === result.submitted}<span class="tag">あなたの手</span>{/if}
        {#if selected === '57'}<b>57で場を流す</b>
        {:else if selected === 'A729'}<b>1729で革命</b>
        {:else if selected.includes('=')}<b>合成数出し</b>
        {:else}<b class="accent">素数</b>{/if}
      </div>
    </div>
    <div class="row recipe" role="group" aria-label="出す札">
      {#each selected as c, i}
        {#if c === '=' || c === '*'}
          <b>{c === '=' ? '＝' : '×'}</b>
        {:else if c !== '^'}
          {@const raised = selected.lastIndexOf('^', i) > selected.lastIndexOf('*', i)}
          <span class:raised><Card card={c} size={raised ? 28 : 36} /></span>
        {/if}
      {/each}
    </div>
    <div class="row recipe" role="group" aria-label="残る札">
      {#if rest}
        <small class="muted">残る札</small>
        {#each rest as c}<Card card={c} size={28} />{/each}
      {:else}
        <small>手札を使い切れます。</small>
      {/if}
    </div>
    <div class="row">
      {#if features.stats}<button class="link" on:click={() => numberInfo(value)}>
          図鑑で見る
        </button>{/if}
      {#key left}<PracticeAdd input={left} />{/key}
      {#if withHole(left)}<a href={familyLink(withHole(left))}>最後の札を変えて練習</a>{/if}
      {#if arrangeHand(left)}<a href={arrangeLink(left)}>同じ札を並べ替える</a>{/if}
    </div>
  </div>
</section>

<style>
  .active {
    border-color: var(--accent);
    color: var(--accent);
    text-decoration: underline;
    text-underline-offset: 4px;
  }
  .value {
    font-size: var(--xl);
  }
  .recipe {
    gap: 4px;
  }
  .raised {
    transform: translateY(-12px);
  }
</style>
