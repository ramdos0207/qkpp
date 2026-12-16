<script lang="ts">
  import { Plus, ChevronRight } from 'lucide-svelte'
  import { go } from '../app'
  import { presets } from './types'
  import { starters, type Starter } from './starters'

  export let startExample: (item: Starter, play: boolean) => void
</script>

<section class="stack">
  <div class="spread">
    <h2>プリセット一覧</h2>
    <button class="primary" on:click={() => go('/rules/compose/empty')}>
      <Plus size={18} />プリセットを新規作成
    </button>
  </div>
  <p class="muted">
    プリセットは、対局で使うルールとパラメータの組み合わせです。新規作成では空のゲームから始めます。
  </p>
  <h3>公式プリセット</h3>
  <div class="official">
    {#each Object.entries(presets) as [id, label]}
      <button on:click={() => go('/rules/compose/' + id)}>
        {label}<ChevronRight size={16} />
      </button>
    {/each}
  </div>
  <details>
    <summary>組み合わせ例　{starters.length}件</summary>
    {#each starters as item}
      <div class="stack example">
        <h4>{item.name}</h4>
        <small>{item.description}</small>
        <small class="muted">
          {presets[item.settings.preset]}　{item.settings.modules.map((m) => m.name).join(' ＋ ')}
        </small>
        <div class="row">
          <button on:click={() => startExample(item, false)}>試験局面と一緒に開く</button>
          <button on:click={() => startExample(item, true)}>{item.seats}人で試し対局</button>
        </div>
      </div>
    {/each}
  </details>
</section>

<style>
  .official {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(220px, 100%), 1fr));
    gap: 8px;
  }
  .official button {
    justify-content: space-between;
    text-align: left;
  }
  .example {
    gap: 8px;
    padding-block: 16px;
    border-bottom: 1px solid var(--line);
  }
</style>
