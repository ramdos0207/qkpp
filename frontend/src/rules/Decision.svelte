<script lang="ts">
  import { effects, verdicts, type Decision } from './conditions'

  export let outcome: Decision
  export let label: string
</script>

<div class="decision">
  <label class="field">
    {label}
    <select bind:value={outcome.verdict}>
      {#each verdicts as [code, name]}<option value={code}>{name}</option>{/each}
    </select>
  </label>
  {#if outcome.verdict < 2}
    <fieldset>
      <legend>受理したときの効果</legend>
      <div class="effects">
        {#each effects as [value, name]}
          <label class="check">
            <input
              type="checkbox"
              checked={!!(outcome.effects & value)}
              on:change={() => (outcome.effects ^= value)}
            />{name}
          </label>
        {/each}
      </div>
    </fieldset>
    {#if outcome.verdict === 1}
      <small class="warning">場の枚数や大小、素数・式の判定も上書きします。</small>
    {/if}
    {#if outcome.effects & 16384}
      <small class="muted">
        この手に既に付いていた場流しや革命などを消し、ここで選んだ効果を付けます。
      </small>
    {/if}
    {#if outcome.effects & 4096}
      <small class="muted">続けて出すときは場が流れます。</small>
    {/if}
  {/if}
</div>

<style>
  .decision {
    display: grid;
    gap: 12px;
    min-width: 0;
  }
  legend {
    font-size: var(--sm);
    padding-bottom: 4px;
  }
  .effects {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 156px), 1fr));
    gap: 4px 8px;
    font-size: var(--sm);
  }
  .warning {
    color: var(--warning);
  }
</style>
