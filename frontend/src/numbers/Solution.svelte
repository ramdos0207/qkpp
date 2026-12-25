<script lang="ts">
  import { puzzleNotation, type Proof } from './learn'
  interface Props {
    proof: Proof
    intended?: string
    classic?: boolean
    noCpuTurn?: boolean
  }

  let { proof, intended = '', classic = false, noCpuTurn = false }: Props = $props()
  const choices = $derived([
    ...new Set(proof.winning.map((action) => puzzleNotation(action, classic))),
  ])
</script>

<div class="stack panel">
  {#if intended}
    <h3>作者の想定手順</h3>
    <p>{intended}</p>
  {/if}
  <h3>{noCpuTurn ? '手番を渡さずに上がる手順' : '双方が最善を尽くすと'}</h3>
  <div class="row">
    {#each proof.line as action, i}
      {#if i}→{/if}
      <strong class="number">{puzzleNotation(action, classic)}</strong>
    {/each}
  </div>
  {#if choices.length > 1}
    <h3>勝てる初手</h3>
    <div class="row">
      {#each choices.slice(0, 8) as item}<span class="number">{item}</span>{/each}
    </div>
    {#if choices.length > 8}
      <details>
        <summary>ほかの{choices.length - 8}手</summary>
        <div class="row">
          {#each choices.slice(8) as item}<span class="number">{item}</span>{/each}
        </div>
      </details>
    {/if}
  {/if}
</div>

<style>
  p {
    white-space: pre-wrap;
  }
  .number {
    background: var(--bg);
    border-radius: var(--radius);
    padding: 4px 8px;
  }
</style>
