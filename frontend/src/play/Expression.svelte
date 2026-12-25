<script lang="ts">
  interface Props {
    text: string
  }

  let { text }: Props = $props()
</script>

{#snippet power(levels: string[], depth: number)}
  {levels[depth] || '□'}{#if depth + 1 < levels.length}<sup>
      {@render power(levels, depth + 1)}
    </sup>{/if}
{/snippet}

<span class="num">
  {#each text.split('*') as part, i}
    {#if i > 0}
      ×
    {/if}
    {@render power(part.replace('=', ' = ').split('^'), 0)}
  {/each}
</span>

<style>
  sup {
    font-size: max(var(--xs), 0.75em);
    line-height: 0;
  }
  sup sup {
    line-height: 1.4;
  }
</style>
