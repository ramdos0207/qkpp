<script lang="ts">
  import { policies, type PolicyRecipe } from './policies'
  import { type Param, type SystemRule, systemRules } from './types'
  export let part: PolicyRecipe
  export let id: SystemRule
  export let params: Param[]
  export let busy: boolean
  export let select: (id: SystemRule) => void
  export let edit: () => void

  $: defaults = params.map((p) => p.default)
  $: summary = examples(id, defaults)

  function examples(id: SystemRule, values: number[]) {
    const [mode, n, cap] = values
    if (!values.every(Number.isInteger)) return ''
    if (id === 'penalty')
      return [1, 2, 3, 4, 5, 8]
        .map((count) => {
          const used = [count, Math.ceil(count / 2), count * 2, 0][mode]
          return count + '枚 → ' + Math.min(used + n, cap) + '枚'
        })
        .join('　')
    if (id === 'exchange')
      return Array.from(
        { length: Math.min(cap, 6) },
        (_, i) => i + 1 + '位と下から' + (i + 1) + '位　' + Math.max(0, mode - n * i) + '枚',
      ).join('　')
    if (id === 'dealAll')
      return mode === 3
        ? '全札を配り切ります。'
        : [5, 7, 11]
            .map(
              (count) =>
                '配札の設定' +
                count +
                '枚 → ' +
                [n, Math.min(54, count + n), Math.max(1, count - n)][mode] +
                '枚',
            )
            .join('　')
    if (id === 'diamondStart')
      return (
        '4人で起点が席1のときは席' +
        ((n % 4) + 1) +
        '、起点が席3のときは席' +
        (((2 + n) % 4) + 1) +
        'から。'
      )
    return ''
  }
</script>

<div class="stack">
  <label class="field">
    配札・進行・組のひな形
    <select
      value={id}
      disabled={busy}
      on:change={(e) => select(e.currentTarget.value as SystemRule)}
    >
      {#each Object.entries(policies) as [value, item]}
        <option {value}>{item.name}</option>
      {/each}
    </select>
  </label>
  <div class="panel stack">
    <div>
      <b>{systemRules[id].name}の差し替え</b>
      <p>{part.detail}</p>
    </div>
    <div class="form-grid">
      {#each params as p}
        <label class="field">
          {p.description}
          {#if p.kind === 'choice'}
            <select bind:value={p.default} disabled={busy}>
              {#each p.options ?? [] as option, i}<option value={i}>{option}</option>{/each}
            </select>
          {:else if p.kind === 'list'}
            <input bind:value={p.list} maxlength="2048" spellcheck="false" disabled={busy} />
            <small class="muted">A〜K・Xをカンマで区切ります。例　2,3,5,7,J,K,X</small>
          {:else}
            <input type="number" min={p.min} max={p.max} bind:value={p.default} disabled={busy} />
          {/if}
        </label>
      {/each}
    </div>
    {#if summary}
      <div>
        <strong>設定例</strong>
        <p class="number">{summary}</p>
      </div>
    {/if}
  </div>
  <small class="muted">
    ここで選んだ値がルールの初期値になります。プリセットと待合室で値を変えられます。
  </small>
  <details>
    <summary>編集用のコードと共有キー</summary>
    <pre>{part.source}</pre>
    {#each params as p}<div><code>{p.key}</code>　{p.description}</div>{/each}
    <button disabled={busy} on:click={edit}>コードを直接編集</button>
  </details>
</div>

<style>
  .panel {
    gap: 12px;
  }
  .number,
  pre,
  code {
    font-size: var(--sm);
  }
  pre {
    margin-block: 12px;
    white-space: pre-wrap;
  }
</style>
