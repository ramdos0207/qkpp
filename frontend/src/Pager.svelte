<script lang="ts">
  export let label: string
  export let total: number
  export let size: number
  export let page: number
  $: count = Math.max(1, Math.ceil(total / size))
  $: if (page >= count) page = count - 1
</script>

{#if count > 1}
  <nav class="row" aria-label={label}>
    <button disabled={!page} on:click={() => page--}>前へ</button>
    <span class="number" aria-live="polite">{page + 1} / {count} ページ</span>
    <button disabled={page + 1 >= count} on:click={() => page++}>次へ</button>
  </nav>
{/if}

<style>
  nav {
    justify-content: center;
  }
</style>
