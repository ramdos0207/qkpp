<script lang="ts">
  export let text: string
</script>

<span class="num">
  {#each text.split('*') as part, i}
    {#if i > 0}
      ×
    {/if}
    {part.split('^')[0].replace('=', ' = ')}
    {#if part.includes('^')}<sup>{part.split('^')[1] || '□'}</sup>{/if}
  {/each}
</span>

<style>
  sup {
    font-size: 0.75em;
    line-height: 0;
  }
</style>
