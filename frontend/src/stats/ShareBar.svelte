<script lang="ts">
  interface Props {
    total: number
    value: number
    rest?: number
  }

  let { total, value, rest = 0 }: Props = $props()
</script>

<span class="track" aria-hidden="true">
  <span style:width={(100 * value) / total + '%'}></span>
  {#if rest}<span class="rest" style:width={(100 * rest) / total + '%'}></span>{/if}
</span>

<style>
  .track {
    display: flex;
    height: 12px;
    border-radius: var(--radius);
    background: var(--line);
    overflow: hidden;
  }
  .track span {
    background: var(--accent);
  }
  .track .rest {
    background: var(--muted);
  }
</style>
