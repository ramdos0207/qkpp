<script lang="ts">
  import { features } from '../features'
  import Card from '../Card.svelte'
  import { prefs, numberInfo } from '../app'
  import { spelling, teachingText, withHole, tip, type Family } from './families'
  import FamilyCause from './FamilyCause.svelte'
  import { arrangeHand, arrangeLink } from './arrange'
  import PracticeAdd from './PracticeAdd.svelte'
  export let task: Family
  export let found: string[]
  export let wrong: string[]
  export let start: (shape: string) => void
  const composites = task.all.filter((m) => !m.prime)
  const strongest = task.primes.reduce<string>(
    (max, m) => (BigInt(m.number) > BigInt(max) ? m.number : max),
    '0',
  )
  let showOthers = !task.primes.length
  let selected =
    task.primes.find((m) => !found.includes(m.cards)) ?? task.primes[0] ?? composites[0]
  $: numeric = $prefs.notation === 'numbers'
  $: pool = showOthers ? composites : task.primes
  function change(others: boolean) {
    showOthers = others
    selected = others
      ? (composites.find((m) => wrong.includes(m.cards)) ?? composites[0])
      : task.primes[0]
  }
</script>

<section class="stack" aria-label="並びの答え">
  {#if task.primes.length}
    <div>
      <h3>□に入る札</h3>
      <div class="row cards">
        {#each task.primes as member}<Card card={member.rank} size={40} />{/each}
      </div>
      {#if tip(task.shape)}<p>{teachingText(tip(task.shape), numeric)}</p>{/if}
    </div>
  {:else}
    <h3>この並びに素数はありません。</h3>
  {/if}
  <div class="tabs" role="group" aria-label="数の種類">
    <button
      disabled={!task.primes.length}
      aria-pressed={!showOthers}
      class:active={!showOthers}
      on:click={() => change(false)}
    >
      素数　{task.primes.length}
    </button>
    <button
      disabled={!composites.length}
      aria-pressed={showOthers}
      class:active={showOthers}
      on:click={() => change(true)}
    >
      合成数　{composites.length}
    </button>
  </div>
  <div class="row" role="group" aria-label="数を選ぶ">
    {#each pool as member}
      <button
        class="number choice"
        class:chosen={selected === member}
        aria-pressed={selected === member}
        on:click={() => (selected = member)}
      >
        <strong>{member.number}</strong>
        <small>
          {found.includes(member.cards)
            ? '出せた'
            : wrong.includes(member.cards)
              ? '間違い'
              : member.prime
                ? '未発見'
                : spelling(member.cards, numeric)}
        </small>
      </button>
    {/each}
  </div>
  <div class="panel stack">
    <div class="row">
      <strong class="number value">{selected.number}</strong>
      <b class:accent={selected.prime}>{selected.prime ? '素数' : '合成数'}</b>
      {#if selected.number === strongest && task.primes.length > 1}<small>
          この並びで最大の素数
        </small>{/if}
    </div>
    {#key selected}
      {#if !selected.prime}<p><FamilyCause member={selected} /></p>{/if}
      <div class="row">
        {#if features.stats}<button class="link" on:click={() => numberInfo(selected.number)}>
            図鑑で見る
          </button>{/if}
        <PracticeAdd input={selected.cards} />
        {#if arrangeHand(selected.cards)}<a href={arrangeLink(selected.cards)}>
            同じ札を並べ替える
          </a>{/if}
      </div>
      <div class="cards scroll" role="group" aria-label="別の位置を選ぶ">
        {#each selected.cards as c, i}
          {@const next = withHole(selected.cards, i)}
          <button
            class="bare"
            disabled={!next || next === task.shape}
            aria-label={i + 1 + '枚目を□にして練習'}
            on:click={() => start(next)}
          >
            <Card card={c} size={44} />
          </button>
        {/each}
      </div>
    {/key}
    <small>別の札を選ぶと、その位置を□にして練習します。</small>
  </div>
</section>

<style>
  .cards {
    display: flex;
    gap: 8px;
    padding: 8px 4px;
  }
  .value {
    font-size: var(--xl);
  }
  .choice {
    flex-direction: column;
    line-height: 1.4;
    gap: 4px;
  }
  .chosen {
    border-color: var(--accent);
    text-decoration: underline;
    text-underline-offset: 4px;
  }
</style>
