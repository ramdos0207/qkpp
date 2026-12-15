<script lang="ts">
  import { describe, type PartStep } from './compiler'
  import { systemRules, type Module } from './types'
  import Reads from './Reads.svelte'
  export let expanded = false
  export let steps: PartStep[]
  export let modules: Module[]
  export let edit: ((step: PartStep) => void) | undefined = undefined
  export let editable: (step: PartStep) => boolean = () => false

  let onlyChanged = false
  const changed = (step: PartStep) =>
    !step.skipped && (step.before !== step.after || step.penalty != null || step.drawTo != null)
  function decision(code: number) {
    switch (code & 255) {
      case 0:
        return '未判定'
      case 128:
        return '拒否'
      case 129:
        return '大小が合わない'
      case 130:
        return '組が作れない'
      case 131:
        return '合成数出しなし'
    }
    return describe(code & 0x3fff)
  }
  $: changes = steps.filter(changed)
  $: names = steps.map(({ id, module }) =>
    module != null
      ? modules[module]?.name || '自作ルール'
      : id
        ? systemRules[id].name
        : '共通の判定',
  )
</script>

{#if steps.length}
  <details open={expanded}>
    <summary>判定の順序　<span class="num">{steps.length}件</span></summary>
    <div class="breakdown">
      {#if changes.length}
        <label class="check">
          <input type="checkbox" bind:checked={onlyChanged} />判定が変わった箇所だけ表示
        </label>
      {:else}
        <small class="muted">どのルールでも判定は変わりませんでした。</small>
      {/if}
      <ol>
        {#each steps as step, i}
          {#if !onlyChanged || changed(step) || !changes.length}
            <li class:changed={changed(step)} class:muted={step.skipped} value={i + 1}>
              <div class="spread">
                <div class="row">
                  <strong>{names[i]}</strong>
                  {#if step.id && step.module != null}<small>
                      {systemRules[step.id].name}の差し替え
                    </small>{/if}
                </div>
                {#if step.skipped}
                  <span>適用なし</span>
                {:else if step.drawTo != null}
                  <strong class="num">
                    席{step.drawTo + 1}に追加ドロー　{step.drawCount ?? 0}枚
                  </strong>
                {:else if step.penalty != null}
                  <strong class="num">{step.penalty}枚引く</strong>
                {:else if step.before === step.after}
                  <small>{decision(step.after)}のまま</small>
                {:else}
                  <span>
                    {decision(step.before)} → <strong>{decision(step.after)}</strong>
                  </span>
                {/if}
              </div>
              {#if step.reason}<small>{step.reason}</small>{/if}
              {#if step.reads?.length}
                <Reads
                  record={step}
                  part={step.module == null ? undefined : modules[step.module]}
                />
              {/if}
              {#if edit && editable(step)}
                <button
                  type="button"
                  class="link"
                  on:click={() => edit?.(step)}
                  aria-label={names[i] + 'をこの手で編集'}
                >
                  この手で編集
                </button>
              {/if}
            </li>
          {/if}
        {/each}
      </ol>
    </div>
  </details>
{/if}

<style>
  .breakdown {
    padding-top: 12px;
    font-size: var(--sm);
  }
  ol {
    padding-left: 24px;
    margin: 8px 0 0;
  }
  li {
    padding: 8px;
    border-left: 4px solid var(--line);
    font-variant-numeric: tabular-nums;
  }
  li.changed {
    border-left-color: var(--accent);
  }
  li + li {
    margin-top: 4px;
  }
  li small {
    font-size: var(--sm);
  }
  .spread {
    gap: 4px;
  }
  button.link {
    margin-inline-start: 8px;
  }
</style>
