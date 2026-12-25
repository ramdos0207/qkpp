<script lang="ts">
  import { onMount } from 'svelte'
  import { Search, X, ArrowRight } from '@lucide/svelte'
  import { feedbackOpen, prefs, route } from './app'
  import { searchLinks, selectedLinks } from './destinations'
  import { normalize } from './numbers/notation'
  interface Props {
    close: () => void
  }

  let { close }: Props = $props()
  let dialog = $state<HTMLDialogElement>()!
  let input = $state<HTMLInputElement>()!
  let list = $state<HTMLElement>()!
  let filter = $state('')
  let current = $state(0)
  function shortcuts(raw: string) {
    const query = normalize(raw)
    const out: { name: string; path: string; group: string }[] = []
    const add = (name: string, path: string) =>
      out.push({ name: '「' + query + '」' + name, path, group: '素数判定' })
    if (/^[0-9ATJQK]+=[0-9ATJQK*^]+$/.test(query))
      add('を検算', 'math/check/' + encodeURIComponent(query))
    if (!/^[0-9ATJQKX]{1,64}$/.test(query) || query.split('X').length > 4) return out
    add(query.includes('X') ? 'のXを調べる' : 'を素数判定', 'math/lookup/' + query)
    if (!query.includes('0') && query.length <= 32) {
      add('を手札にして探す', 'math/hand/' + query)
    }
    return out
  }
  const links = $derived(selectedLinks($prefs.homeLinks))
  const top = $derived(filter.trim() ? [] : links)
  const matches = $derived([
    ...top,
    ...shortcuts(filter),
    ...searchLinks(filter).filter((d) => !top.includes(d)),
  ])
  const active = $derived(matches[current])
  const start = $route
  $effect(() => {
    if ($route !== start && dialog?.open) dialog.close()
  })
  onMount(() => {
    dialog.showModal()
    input.focus()
  })
  function key(event: KeyboardEvent) {
    if (event.isComposing || event.metaKey || event.ctrlKey || event.altKey) return
    if (event.key === 'Enter') {
      const link = list.querySelector<HTMLElement>('#page-' + current)
      if (link) {
        event.preventDefault()
        link.click()
      }
      return
    }
    if (!['ArrowDown', 'ArrowUp'].includes(event.key) || !matches.length) return
    event.preventDefault()
    const length = matches.length
    current = (current + length + (event.key === 'ArrowDown' ? 1 : -1)) % length
    const target = list.querySelector<HTMLElement>('#page-' + current)
    target?.scrollIntoView({ block: 'nearest' })
  }
</script>

<dialog closedby="any" bind:this={dialog} aria-labelledby="finder-title" onclose={close}>
  <div class="spread">
    <h2 id="finder-title">機能を探す</h2>
    <button class="bare" aria-label="閉じる" onclick={() => dialog.close()}>
      <X size={20} />
    </button>
  </div>
  <div class="search">
    <Search size={20} />
    <input
      type="search"
      maxlength="120"
      bind:this={input}
      aria-label="機能名やキーワード"
      placeholder="例　数譜、革命、QK、6=2*3"
      autocomplete="off"
      bind:value={filter}
      oninput={() => {
        current = 0
        list.scrollTop = 0
      }}
      onkeydown={key}
    />
  </div>
  <nav bind:this={list} aria-label="移動先">
    {#each matches as item, i}
      {#if !filter.trim() && (!i || i === top.length || (i > top.length && matches[i - 1].group !== item.group))}
        <h3>{i < top.length ? 'よく使う機能' : item.group}</h3>
      {/if}
      {#snippet label()}
        <span class="name">{item.name}</span>
        {#if filter.trim()}<small class="muted">{item.group}</small>{/if}
        <ArrowRight size={16} />
      {/snippet}
      {#if item.path === 'feedback'}
        <button
          class="bare"
          class:chosen={current === i}
          id={'page-' + i}
          aria-haspopup="dialog"
          onclick={() => {
            dialog.close()
            feedbackOpen.set(true)
          }}
        >
          {@render label()}
        </button>
      {:else}
        <a
          class:chosen={current === i}
          id={'page-' + i}
          href={'#/' + item.path}
          onclick={() => dialog.close()}
        >
          {@render label()}
        </a>
      {/if}
    {:else}
      <p>見つかりませんでした。</p>
    {/each}
  </nav>
  <small class="muted" role="status">
    {#if active}<span class="sr-only">{active.name}　</span>{/if}{matches.length}件
  </small>
</dialog>

<style>
  dialog {
    width: min(560px, 94vw);
    padding: 16px;
    max-height: 90dvh;
  }
  .search {
    display: flex;
    gap: 8px;
    align-items: center;
    margin-block: 12px;
  }
  input {
    min-width: 0;
    flex: 1;
  }
  nav {
    max-height: min(52dvh, 480px);
    overflow: auto;
    overscroll-behavior: contain;
    margin-bottom: 12px;
  }
  h3 {
    font-size: var(--sm);
    margin-block: 12px 4px;
  }
  nav button {
    width: 100%;
    font-weight: 400;
    text-align: left;
  }
  nav :is(a, button) {
    padding: 8px 12px;
    min-height: 44px;
    display: flex;
    align-items: center;
    gap: 8px;
    border-radius: var(--radius);
    color: var(--text);
    text-decoration: none;
    font-size: var(--sm);
  }
  nav :is(a, button):is(.chosen, :hover, :focus-visible) {
    color: var(--accent);
    background: var(--surface);
  }
  .name {
    flex: 1;
    overflow-wrap: anywhere;
  }
  nav :global(svg) {
    flex: none;
  }
</style>
