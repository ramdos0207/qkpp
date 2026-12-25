<script lang="ts">
  import Parameters from './Parameters.svelte'
  import PresetDeck from './PresetDeck.svelte'
  import { featureDescriptions, openHandsLabel } from '../types'
  import Penalty from '../Penalty.svelte'
  import NumberKinds, { knownKinds } from '../NumberKinds.svelte'
  import type { Data } from './preset-editor'

  interface Props {
    p: Data
    inactive?: boolean
    invalidParams?: boolean
    set: (row: Data, key: string, value: unknown) => void
    commit: () => void
  }

  let { p, inactive = false, invalidParams = $bindable(false), set, commit }: Props = $props()

  const labels: Record<string, string> = {
    handSize: '配札枚数',
    penalty: '誤宣言で引く枚数',
    kind: '出せる数',
    base: '進数',
    cutNumber: featureDescriptions.cut57.name + 'の数',
    revolutionNumber: featureDescriptions.revolution1729.name + 'の数',
    refill: '山札の補充',
    openHands: openHandsLabel,
  }
  const groups = [
    { title: '配札と進行', keys: ['handSize', 'refill', 'penalty', 'openHands'] },
    { title: '数の判定', keys: ['base', 'kind', 'cutNumber', 'revolutionNumber'] },
  ]
</script>

<div class="columns" class:inactive>
  <div class="page">
    <label class="field name">
      ゲーム名<input
        value={p.name ?? ''}
        maxlength="80"
        onchange={(e) => set(p, 'name', e.currentTarget.value)}
      />
    </label>
    {#each groups as group}
      {@const keys = group.keys.filter((k) =>
        ['string', 'number', 'boolean'].includes(typeof p.params[k]),
      )}
      {#if keys.length}
        <section class="stack group">
          <h2>{group.title}</h2>
          <div class="grid">
            {#each keys as k}
              {@const v = p.params[k]}
              {#if typeof v === 'boolean'}
                <label class="check">
                  <input
                    type="checkbox"
                    checked={v}
                    onchange={(e) => set(p.params, k, e.currentTarget.checked)}
                  />
                  {labels[k] ?? k}
                </label>
              {:else if k === 'penalty' && typeof v === 'number' && v >= -1}
                <div class="penalty">
                  <Penalty value={v} change={(n) => set(p.params, k, n)} />
                </div>
              {:else if k === 'kind' && typeof v === 'string' && knownKinds(v)}
                <div class="kinds">
                  <NumberKinds
                    selected={v.split(',')}
                    change={(values) => set(p.params, k, values.join(','))}
                  />
                </div>
              {:else}
                <label class="field">
                  {labels[k] ?? k}
                  {#if k === 'refill' && ['fifo', 'shuffle', 'none'].includes(v)}
                    <select value={v} onchange={(e) => set(p.params, k, e.currentTarget.value)}>
                      <option value="fifo">古い順</option>
                      <option value="shuffle">シャッフル</option>
                      <option value="none">補充しない</option>
                    </select>
                  {:else if typeof v === 'number'}
                    <input
                      type="number"
                      value={v}
                      onchange={(e) => set(p.params, k, e.currentTarget.valueAsNumber)}
                    />
                  {:else}
                    <input value={v} onchange={(e) => set(p.params, k, e.currentTarget.value)} />
                  {/if}
                </label>
              {/if}
            {/each}
          </div>
        </section>
      {/if}
    {/each}
    <Parameters
      params={p.params}
      {labels}
      change={(values) => set(p, 'params', values)}
      bind:invalid={invalidParams}
    />
    <section class="stack group">
      <h2>図鑑と仮配札</h2>
      <label class="check">
        <input
          type="checkbox"
          checked={p.book?.type === 'decimal'}
          onchange={(e) => set(p, 'book', e.currentTarget.checked ? { type: 'decimal' } : null)}
        />
        出した十進数を図鑑に自己申告する
      </label>
      <label class="field">
        botの仮配札で復元する情報<select
          value={p.simulation ?? ''}
          onchange={(e) => set(p, 'simulation', e.currentTarget.value || null)}
        >
          <option value="">指定なし</option>
          <option value="numbers">素数大富豪</option>
          <option value="classic">普通の大富豪</option>
        </select>
      </label>
    </section>
  </div>
  <PresetDeck deck={p.deck} {commit} />
</div>

<style>
  .columns {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(20rem, 100%), 1fr));
    align-items: start;
    gap: 32px;
  }
  .columns.inactive {
    display: none;
  }
  .name {
    font-size: var(--lg);
    line-height: 1.4;
    gap: 12px;
  }
  .group {
    gap: 12px;
  }
  .group + .group {
    padding-top: 16px;
    border-top: 2px solid var(--line);
  }
  .group .grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(10rem, 100%), 1fr));
    gap: 12px 16px;
    align-items: end;
  }
  .penalty,
  .group .check,
  .kinds {
    grid-column: 1 / -1;
  }
</style>
