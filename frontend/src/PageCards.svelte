<script lang="ts">
  interface Props {
    label: string
    pages: { path: string; name: string }[]
  }

  let { label, pages }: Props = $props()
</script>

{#if pages.length}
  <nav class="subnav" aria-label={label}>
    {#each pages as page}
      <a href={'#/' + page.path}>{page.name}</a>
    {/each}
  </nav>
{/if}

<style>
  .subnav {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 16px;
    border-bottom: 2px solid var(--line);
    padding-bottom: 4px;
  }
  a {
    display: inline-flex;
    align-items: center;
    min-height: 44px;
    font-size: var(--sm);
    font-weight: 700;
    color: var(--muted);
    text-decoration: none;
  }
  a:hover,
  a:focus-visible {
    color: var(--accent);
    text-decoration: underline;
  }
</style>
