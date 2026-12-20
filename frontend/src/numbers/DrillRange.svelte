<script lang="ts">
  import { features } from '../features'
  import { startDrill } from './drill-range'

  export let tokens: string[]
  export let name: string
  let mix = true
</script>

{#if features.stats && features.learn && tokens.length}
  <details>
    <summary>この範囲で練習　{tokens.length}件</summary>
    <div class="row">
      <button on:click={() => startDrill(name, tokens, mix)}>暗記練習を始める</button>
      <label class="check">
        <input type="checkbox" bind:checked={mix} />1か所変えた数を混ぜる
      </label>
    </div>
  </details>
{/if}

<style>
  .row {
    padding: 12px 0;
  }
  label {
    font-size: var(--sm);
  }
</style>
