<script lang="ts">
  import { ChevronRight } from 'lucide-svelte'
  import type { PageLink } from './destinations'

  export let label: string
  export let pages: (PageLink & { detail?: string })[]
</script>

<nav aria-label={label} class:paired={pages.length === 4}>
  {#each pages as { path, name, detail }}
    <a href={'#/' + path}>
      <strong>{name}</strong>
      <ChevronRight size={16} />
      {#if detail}<small>{detail}</small>{/if}
    </a>
  {/each}
</nav>

<style>
  nav {
    display: grid;
    grid-auto-flow: column;
    grid-auto-columns: minmax(0, 1fr);
    gap: 16px;
  }
  a {
    display: grid;
    grid-template-columns: 1fr auto;
    align-items: center;
    align-content: center;
    gap: 4px;
    border: 2px solid var(--line);
    border-radius: var(--large-radius);
    padding: 16px 12px;
    text-decoration: none;
    line-height: 1.4;
    text-wrap: balance;
  }
  strong {
    color: var(--text);
    font-size: var(--lg);
  }
  small {
    grid-column: 1 / -1;
    color: var(--muted);
  }
  .paired a {
    align-content: start;
  }
  a:hover,
  a:focus-visible {
    border-color: var(--accent);
  }
  a:hover strong,
  a:focus-visible strong {
    color: var(--accent);
  }
  @media (max-width: 767px) {
    nav {
      grid-auto-flow: row;
      gap: 8px;
    }
    nav.paired {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
    a {
      padding: 12px;
    }
    strong {
      font-size: var(--md);
    }
  }
</style>
