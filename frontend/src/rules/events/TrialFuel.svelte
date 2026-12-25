<script lang="ts">
  import type { TrialFuel } from './types'

  let { fuel, actor }: { fuel: TrialFuel; actor?: string } = $props()

  function percent(used: number, limit: number) {
    if (used === 0) return '0%'
    if (used === limit) return '100%'
    const rate = (used / limit) * 100
    if (rate < 0.1) return '0.1%未満'
    return Math.min(99.9, rate).toFixed(1) + '%'
  }
</script>

{#snippet rate(used: number, limit: number)}
  <b class="num" class:warning={used >= limit * 0.9}>{percent(used, limit)}</b>
{/snippet}

{#snippet amount(label: string, used: number, limit: number)}
  <div class="row">
    <span>{label}</span>
    <span class="num">{used} / {limit} fuel</span>
    {@render rate(used, limit)}
  </div>
{/snippet}

<section aria-label="fuel使用率">
  {#if fuel.rule.warning}<p class="error" role="alert">{fuel.rule.warning}</p>{/if}
  <details>
    <summary>
      fuel使用率
      {#if fuel.bot}
        <span>{actor}のbot {@render rate(fuel.bot.used, fuel.bot.limit)}</span>
      {/if}
      {#if !fuel.rule.warning || fuel.rule.used}
        <span>
          ルール（{actor ? '直前の操作' : '配札'}）{@render rate(fuel.rule.used, fuel.limit)}
        </span>
        {#if fuel.rule.callback}
          <span>関数1回の最大 {@render rate(fuel.rule.peak, fuel.callbackLimit)}</span>
        {/if}
      {/if}
      <span>画面表示 {@render rate(fuel.view.used, fuel.limit)}</span>
    </summary>
    {#if fuel.bot}
      {@render amount('botの思考（generate と choose の合計）', fuel.bot.used, fuel.bot.limit)}
      {@render amount('botの初期化', fuel.bot.init, fuel.bot.initLimit)}
    {/if}
    {#each [fuel.rule, fuel.view] as usage, i}
      {#if !usage.warning || usage.used}
        {@render amount(i ? '画面表示' : actor ? '直前の操作' : '配札', usage.used, fuel.limit)}
        {#if usage.callback}
          {@render amount('消費が最大の関数　' + usage.callback, usage.peak, fuel.callbackLimit)}
        {/if}
      {/if}
    {/each}
  </details>
</section>

<style>
  section {
    font-size: var(--sm);
  }
  details {
    background: var(--surface);
    border-radius: var(--radius);
    padding: 8px 12px;
  }
  summary span {
    display: inline-block;
    margin-left: 12px;
    font-weight: 400;
  }
  .row {
    margin-top: 8px;
    gap: 4px 12px;
  }
  .row span:first-child {
    flex: 1 1 16em;
  }
</style>
