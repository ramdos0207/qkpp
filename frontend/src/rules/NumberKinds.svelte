<script lang="ts" module>
  import type { Settings } from './types'

  type Kinds = Settings['allow']
  const labels = { prime: '素数', semiprime: '半素数', composite: '合成数' }
  const kinds = Object.keys(labels) as Kinds

  export function knownKinds(value: string) {
    return !value || value.split(',').every((k) => Object.hasOwn(labels, k))
  }
</script>

<script lang="ts">
  interface Props {
    selected: string[]
    change: (values: Kinds) => void
  }

  let { selected, change }: Props = $props()
</script>

<fieldset>
  <legend>式なしで出せる数（特殊役を除く）</legend>
  <div class="row">
    {#each kinds as kind}
      <label class="check">
        <input
          type="checkbox"
          checked={selected.includes(kind)}
          onchange={(e) =>
            change(
              kinds.filter((k) => (k === kind ? e.currentTarget.checked : selected.includes(k))),
            )}
        />
        {labels[kind]}
      </label>
    {/each}
  </div>
</fieldset>

<style>
  legend {
    font-size: var(--sm);
    padding-bottom: 4px;
  }
  .row {
    gap: 4px 16px;
  }
</style>
