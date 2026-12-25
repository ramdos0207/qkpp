<script lang="ts">
  import { Minus, Plus } from '@lucide/svelte'
  import type { Equation } from './equation'
  import type { Field } from './types'

  interface Props {
    equation: Equation
    selected: Field
    base: number
    busy: boolean
    focus: (name: string) => void
    row: (field: Field, count: number) => void
  }

  let { equation, selected, base, busy, focus, row }: Props = $props()

  const factors = $derived(equation.factors)
  const count = $derived(equation.terms.length)
</script>

{#snippet entry(term: Equation['left'], placeholder: string)}
  {@const { field, value, length } = term}
  {@const main = field.name === 'cards'}
  {@const label = field.label ?? field.name}
  <button
    class="number"
    class:empty-field={!length}
    aria-label={main ? undefined : label + '　' + length + '枚' + (value ? '　' + value : '')}
    title={label + 'に入力'}
    aria-pressed={selected === field}
    onclick={() => focus(field.name)}
  >
    {#if main}<small>{label} {length}枚</small>{/if}
    {#if value}<span class="num scroll">{value}</span>
    {:else if !main}<span>{placeholder}</span>{/if}
  </button>
{/snippet}

<div class="equation row" role="group" aria-label={factors ? '出す札と因数分解' : '出す札'}>
  {@render entry(equation.left, '')}
  {#each equation.terms as term, i}
    <div class="term" role="group" aria-label={'因数' + (i + 1)}>
      <b>{i ? '×' : '='}</b>
      {@render entry(term.base, '底')}
      {#each term.levels as level}
        <sup>{@render entry(level, '指数')}</sup>
      {/each}
    </div>
  {/each}
  {#if factors}
    <div class="row tools">
      <button
        disabled={busy || count >= (factors.max ?? 128)}
        onclick={() => factors && row(factors, count + 1)}
      >
        <Plus size={16} aria-hidden="true" />因数を追加
      </button>
      {#if count}
        <button
          class="icon"
          disabled={busy}
          aria-label="最後の行を削除"
          title="最後の因数を削除"
          onclick={() => factors && row(factors, count - 1)}
        >
          <Minus size={16} />
        </button>
      {/if}
    </div>
  {/if}
  {#if base !== 10}<small>{base}進数</small>{/if}
</div>

<style>
  .equation {
    gap: 8px;
    align-items: end;
  }
  .term {
    display: flex;
    align-items: end;
    gap: 4px;
    max-width: 100%;
  }
  b {
    line-height: 44px;
    margin-right: 4px;
    font-size: var(--xl);
  }
  .number {
    font-size: var(--md);
    line-height: 1.4;
    padding: 4px 12px;
    min-width: 48px;
    background: var(--bg);
  }
  .equation > .number {
    flex-wrap: wrap;
    gap: 4px 8px;
  }
  .number[aria-pressed='true'] {
    border-color: var(--accent);
    color: var(--accent);
  }
  .number small {
    white-space: nowrap;
  }
  .empty-field {
    font-size: var(--sm);
    color: var(--muted);
    border-style: dashed;
  }
  .empty-field[aria-pressed='true'] {
    border-style: solid;
  }
  sup {
    min-width: 0;
    margin-bottom: 24px;
  }
  sup + sup {
    margin-bottom: 40px;
  }
  sup + sup + sup {
    margin-bottom: 56px;
  }
  sup button {
    padding: 4px 8px;
    min-height: 32px;
    min-width: 36px;
    font-size: var(--md);
  }
  sup .empty-field {
    font-size: var(--xs);
  }
  .tools {
    margin-bottom: 4px;
  }
  .tools button {
    padding-inline: 8px;
    min-height: 36px;
  }
  .tools .icon {
    width: 36px;
  }
  @media (max-width: 767px) {
    .equation {
      gap: 8px 4px;
    }
    .number {
      padding-inline: 8px;
      min-width: 40px;
    }
    .equation > .number {
      flex-direction: column;
      gap: 4px;
    }
    .number small {
      font-size: var(--xs);
    }
    sup button {
      padding-inline: 4px;
      min-width: 32px;
      font-size: var(--sm);
    }
    .empty-field {
      font-size: var(--xs);
    }
    b {
      margin-right: 0;
      font-size: var(--lg);
    }
  }
</style>
