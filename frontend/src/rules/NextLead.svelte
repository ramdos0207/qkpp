<script lang="ts">
  import { when, leader, leadingRanks, leadText } from './lead'
  import type { Program } from './conditions'
  export let program: Program
</script>

<details open={!!program.lead}>
  <summary>
    次の場を始める人を変える{#if program.lead}<small>　{leadText(program.lead)}</small>{/if}
  </summary>
  <div class="inner stack">
    <label class="check">
      <input
        type="checkbox"
        checked={!!program.lead}
        on:change={(e) =>
          (program.lead = e.currentTarget.checked
            ? { when: 'always', who: 'next', rank: 7, count: 3, seat: 1, key: '' }
            : undefined)}
      />
      場が流れた後の手番を指定する
    </label>
    {#if program.lead}
      <div class="row">
        <label class="field">
          適用する場面
          <select bind:value={program.lead.when}>
            {#each Object.entries(when) as [id, title]}<option value={id}>{title}</option>{/each}
          </select>
        </label>
        {#if program.lead.when === 'rank'}
          <label class="field">
            場に含む札
            <select bind:value={program.lead.rank}>
              {#each Array.from(leadingRanks) as symbol, i}<option value={i + 1}>
                  {symbol}
                </option>{/each}
            </select>
          </label>
        {:else if program.lead.when === 'count'}
          <label class="field">
            何枚以上
            <input type="number" min="1" max="128" bind:value={program.lead.count} />
          </label>
        {/if}
      </div>
      <div class="row">
        <label class="field">
          次に出す人
          <select bind:value={program.lead.who}>
            {#each Object.entries(leader) as [id, title]}<option value={id}>{title}</option>{/each}
          </select>
        </label>
        {#if program.lead.who === 'seat'}
          <label class="field">
            席番号<input type="number" min="1" max="16" bind:value={program.lead.seat} />
          </label>
          <label class="field">
            待合室の共有キー（任意）<input
              maxlength="48"
              placeholder="例　nextLeader"
              bind:value={program.lead.key}
            />
          </label>
        {/if}
      </div>
      {#if ['fewest', 'most'].includes(program.lead.who)}
        <small>
          同じ枚数なら通常の手番の人から進行方向に近い人を優先します。追加ドローも反映します。
        </small>
      {/if}
      <small>
        「場を流す」効果とは別に指定します。上がり・退出した席は除き、パスした人も次の場から参加します。1手の判定には出ないため「試し対局」で確認してください。
      </small>
    {/if}
  </div>
</details>

<style>
  .inner {
    padding: 12px 0;
    gap: 12px;
  }
  .field,
  input,
  select {
    max-width: 100%;
    min-width: 0;
  }
  input[type='number'] {
    width: 96px;
  }
</style>
