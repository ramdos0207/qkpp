<script lang="ts">
  interface Props {
    label: string
    total: number
    size: number
    page: number
  }

  let { label, total, size, page = $bindable() }: Props = $props()
  const count = $derived(Math.max(1, Math.ceil(total / size)))
  $effect(() => {
    if (page >= count) page = count - 1
  })
</script>

{#if count > 1}
  <nav class="row" aria-label={label}>
    <button disabled={!page} onclick={() => page--}>前へ</button>
    <span class="number" aria-live="polite">{page + 1} / {count} ページ</span>
    <button disabled={page + 1 >= count} onclick={() => page++}>次へ</button>
  </nav>
{/if}

<style>
  nav {
    justify-content: center;
  }
</style>
