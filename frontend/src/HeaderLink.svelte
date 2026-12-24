<script lang="ts">
  import { onDestroy, tick } from 'svelte'
  import { route } from './app'
  import type { PageLink } from './destinations'

  export let path: string
  export let name: string
  export let pages: PageLink[] = []
  export let active = false
  export let kind: 'section' | 'action' | 'signin' | 'profile' = 'section'
  export let expanded: string | undefined

  let trigger: HTMLAnchorElement
  let list: HTMLUListElement
  let leaveTimer: number
  $: open = expanded === path

  onDestroy(() => clearTimeout(leaveTimer))
  function show() {
    clearTimeout(leaveTimer)
    expanded = pages.length ? path : undefined
  }
  function close() {
    clearTimeout(leaveTimer)
    if (expanded === path) expanded = undefined
  }
  async function key(event: KeyboardEvent) {
    if (event.key === 'Escape' && open) {
      trigger.focus()
      close()
    } else if (pages.length && event.key === 'ArrowDown' && event.currentTarget === trigger) {
      event.preventDefault()
      show()
      await tick()
      list?.querySelector('a')?.focus()
    }
  }
</script>

<div
  role="group"
  class:side={kind !== 'section'}
  on:pointerenter={(event) => {
    if (event.pointerType === 'mouse') show()
  }}
  on:pointerleave={() => {
    // Allow the pointer to cross the corner on its way to the wider list.
    if (open && !list?.contains(document.activeElement)) leaveTimer = window.setTimeout(close, 160)
  }}
  on:focusout={(event) => {
    if (!event.currentTarget.contains(event.relatedTarget as Node)) close()
  }}
>
  <a
    bind:this={trigger}
    class={kind}
    href={'#/' + path}
    aria-label={name}
    title={kind === 'action' ? name : undefined}
    aria-current={active ? 'page' : undefined}
    aria-expanded={pages.length ? open : undefined}
    on:focus={() => {
      if (trigger.matches(':focus-visible')) show()
    }}
    on:keydown={key}
    on:click={close}
  >
    <slot>{name}</slot>
  </a>
  {#if open}
    <ul bind:this={list} aria-label={name}>
      {#each pages as page}
        <li>
          <a
            href={'#/' + page.path}
            aria-current={$route.join('/') === page.path ? 'page' : undefined}
            on:keydown={key}
            on:click={close}
          >
            {page.name}
          </a>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  div {
    display: flex;
    position: relative;
  }
  div:has(.profile) {
    min-width: 0;
  }
  a {
    color: var(--text);
    text-decoration: none;
    font-weight: 700;
    display: flex;
    align-items: center;
    min-height: 44px;
    gap: 8px;
  }
  .section {
    border-bottom: 4px solid transparent;
    padding-top: 4px;
    white-space: nowrap;
  }
  a:hover,
  a[aria-current],
  a[aria-expanded='true'] {
    color: var(--accent);
  }
  .section[aria-current] {
    border-color: var(--accent);
  }
  .signin,
  .profile {
    font-size: var(--sm);
    margin-left: clamp(0px, calc(4vw - 1.5rem), 12px);
    white-space: nowrap;
    min-width: 0;
  }
  .signin {
    padding: 8px clamp(8px, calc(5vw - 1.5rem), 16px);
    flex-shrink: 0;
    border: 2px solid var(--line);
    border-radius: var(--radius);
  }
  .action {
    justify-content: center;
    width: 40px;
    position: relative;
    flex: none;
  }
  ul {
    position: absolute;
    z-index: 10;
    top: 100%;
    left: 50%;
    transform: translateX(-50%);
    width: max-content;
    max-width: min(20rem, 48vw);
    max-height: calc(100dvh - 88px);
    overflow-y: auto;
    list-style: none;
    padding: 8px;
    background: var(--bg);
    border: 2px solid var(--line);
    border-radius: var(--large-radius);
  }
  .side ul {
    left: auto;
    right: 0;
    transform: none;
  }
  .action + ul {
    right: -48px;
  }
  li a {
    padding: 8px 16px;
    font-size: var(--sm);
    border-radius: var(--radius);
  }
  li a:hover,
  li a:focus-visible {
    background: var(--surface);
  }
  @media (max-width: 767px), (hover: none) and (pointer: coarse) {
    .signin,
    .profile {
      margin-left: 0;
    }
    .signin {
      border: 0;
      padding: 4px;
    }
    .action {
      width: 36px;
    }
    ul {
      max-width: 56vw;
    }
  }
</style>
