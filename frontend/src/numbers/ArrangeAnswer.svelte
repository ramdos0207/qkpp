<script lang="ts">
  import { features } from '../features'
  import { numberInfo, prefs } from '../app'
  import Card from '../Card.svelte'
  import { compare, rememberOrder, type Arrangement, type Play } from './arrange'
  import { familyLink, withHole, teachingText } from './families'
  import PracticeAdd from './PracticeAdd.svelte'

  export let task: Arrangement
  export let moves: Play[]
  const best = task.options[0]
  const entries = task.options.map((opt) => moves.find((m) => m.number === opt.number) ?? opt)
  const pageSize = 8
  const second = entries.findIndex((p, i) => i > 0 && moves.includes(p))
  let index = second >= 0 ? second : Math.min(1, entries.length - 1)
  let offset = Math.floor(Math.max(0, index) / pageSize) * pageSize
  $: mine = moves.map((m) => m.number)
  $: selected = entries[index]
  $: pair = selected && index ? [entries[0], selected] : entries.slice(0, 1)
</script>

<div class="stack">
  <div>
    <h3>覚えるポイント</h3>
    <p>{teachingText(rememberOrder(task), $prefs.notation === 'numbers')}</p>
  </div>
  {#if best}
    <div class="compare">
      {#each pair as item, i}
        <section class="panel stack">
          <h3>
            {i ? index + 1 + '番目' : task.reverse ? '最小の素数' : '最大の素数'}
            {#if mine.includes(item.number)}<small class="accent">出せた</small>{/if}
          </h3>
          <div class="scroll recipe" role="group" aria-label={i ? '比較する並び' : '最も強い並び'}>
            {#each item.text as c}<Card card={c} size={36} />{/each}
          </div>
          {#if item.values.length}<small class="num">X = {item.values.join('、')}</small>{/if}
          <button
            class="num link number"
            aria-label={item.number + (features.stats ? 'の図鑑を開く' : 'の詳細を開く')}
            on:click={() => numberInfo(item.number)}
          >
            {item.number}
          </button>
          <div>
            {#key item}<PracticeAdd input={item.values.length ? item.number : item.text} />{/key}
          </div>
          {#if !item.values.length}<a href={familyLink(withHole(item.text))}>
              最後の札を変えて練習
            </a>{/if}
        </section>
      {/each}
    </div>
    {#if index}
      <p class="number">
        {compare(best.number, selected.number)}{task.reverse
          ? '革命中は小さい数が強くなります。'
          : ''}
      </p>
    {/if}
    <div class="spread">
      <h3>作れる素数　{entries.length}個</h3>
      {#if entries.length > pageSize}
        <div class="row">
          <button disabled={!offset} on:click={() => (index = offset -= pageSize)}>前へ</button>
          <small class="num">{offset + 1}〜{Math.min(entries.length, offset + pageSize)}</small>
          <button
            disabled={offset + pageSize >= entries.length}
            on:click={() => (index = offset += pageSize)}
          >
            次へ
          </button>
        </div>
      {/if}
    </div>
    {#if entries.length > 1}
      <p>強い順に並んでいます。数を選ぶと一番強い並びと比べられます。</p>
      <div class="row">
        {#each entries.slice(offset, offset + pageSize) as value, i}
          <button
            class="number"
            class:selected={index === i + offset}
            aria-pressed={index === i + offset}
            on:click={() => (index = i + offset)}
          >
            {value.number}
          </button>
        {/each}
      </div>
    {/if}
    <small class="muted">
      同じ数になる並びは1例だけ示します。自分で出した並びがあれば優先します。
    </small>
  {:else}
    <p>この手札をすべて使って作れる素数はありません。</p>
  {/if}
</div>

<style>
  .compare {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(260px, 100%), 1fr));
    gap: 12px;
  }
  .recipe {
    display: flex;
    gap: 4px;
    padding: 8px 0;
  }
  .panel {
    gap: 8px;
    padding: 16px;
  }
  .panel .link {
    justify-content: start;
    width: max-content;
    max-width: 100%;
    overflow-x: auto;
    font-size: var(--lg);
  }
  .selected {
    border-color: var(--accent);
    color: var(--accent);
    text-decoration: underline;
    text-underline-offset: 4px;
  }
</style>
