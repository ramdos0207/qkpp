<script lang="ts">
  import type { Reading } from './board'
  interface Props {
    value: Reading
  }

  let { value }: Props = $props()
</script>

<div class="reading" class:prime={value.prime} aria-live="polite">
  {#if value.number}<div class="number large">{value.number}</div>{/if}
  <h2 class:accent={value.prime} class:error={value.mistake} class:muted={!value.number}>
    {value.verdict}
  </h2>
  {#if value.detail}<div class="number detail">{value.detail}</div>{/if}
</div>

<style>
  .reading {
    display: grid;
    place-items: center;
    align-content: center;
    padding: 16px;
    gap: 8px;
    text-align: center;
    min-height: 192px;
    background: var(--surface);
    border-radius: var(--large-radius);
  }
  .prime {
    background: var(--subtle);
  }
  h2,
  .large {
    font-size: var(--xxl);
    line-height: 1.4;
    font-weight: 700;
    min-width: 0;
  }
  .detail {
    font-size: var(--lg);
    min-width: 0;
  }
</style>
