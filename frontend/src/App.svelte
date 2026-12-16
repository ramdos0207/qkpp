<script lang="ts">
  import { Bell, Settings, X, Menu, UserRound, Search } from 'lucide-svelte'
  import {
    banner,
    route,
    prefs,
    me,
    online,
    ready,
    modalNumber,
    connect,
    go,
    identityVersion,
  } from './app'
  import Avatar from './Avatar.svelte'
  import Home from './Home.svelte'
  import NumberDialog from './NumberDialog.svelte'
  import FindPage from './FindPage.svelte'

  const play = () => import('./play/Play.svelte')
  const numbers = () => import('./numbers/Numbers.svelte')
  const routes: Record<string, () => Promise<{ default: import('svelte').Component }>> = {
    play,
    guide: () => import('./Guide.svelte'),
    room: play,
    watch: play,
    overlay: play,
    replay: play,
    math: numbers,
    rules: () => import('./rules/events/Editor.svelte'),
    presets: () => import('./rules/events/Editor.svelte'),
    user: () => import('./User.svelte'),
    clubs: () => import('./Clubs.svelte'),
    settings: () => import('./Settings.svelte'),
    notices: () => import('./Notices.svelte'),
    stats: () => import('./stats/Stats.svelte'),
    history: () => import('./History.svelte'),
    events: () => import('./Events.svelte'),
  }
  const nav = [
    ['', 'ホーム'],
    ['play', 'プレイ'],
    ['math', '素数判定'],
    ['stats', '統計'],
    ['learn', '学習'],
  ]
  const extras = [
    ['guide', '使い方'],
    ['history', '対局履歴'],
    ['events', '大会'],
    ['rules', 'ルールとプリセット'],
    ['clubs', 'クラブ'],
    ['user', 'ユーザー'],
    ['settings', '設定'],
    ['notices', '通知'],
  ]
  let menu = false
  let searching = false
  function findPage() {
    close()
    searching = true
  }
  $: section = $route[0]
  $: active = ['room', 'watch', 'replay', 'events', 'history', 'rules'].includes(section)
    ? 'play'
    : section
  $: overlay = section === 'overlay'
  $: document.body.classList.toggle('overlay', overlay)
  // Numbers handles both routes. Re-importing it on a change between them
  // would mount it twice and consume a pending score sheet on the first mount.
  $: pageId = section === 'learn' ? 'math' : section
  $: page = Object.hasOwn(routes, pageId) ? routes[pageId]() : undefined
  $: title = [...nav, ...extras].find(([slug]) => slug === section)?.[1] || '素数大富豪'
  function close() {
    menu = false
  }
  function handleKey(event: KeyboardEvent) {
    if (event.key === 'Escape') close()
    if (
      !overlay &&
      $prefs.findShortcut &&
      (event.ctrlKey || event.metaKey) &&
      !event.altKey &&
      !event.shiftKey &&
      !event.defaultPrevented &&
      !event.isComposing &&
      event.key.toLowerCase() === 'k' &&
      !document.querySelector('dialog[open]') &&
      !(event.target as HTMLElement)?.closest?.('input,textarea,select,[contenteditable="true"]')
    ) {
      event.preventDefault()
      findPage()
    }
  }
</script>

<svelte:head><title>{section ? title + ' | QK++' : 'QK++ | 素数大富豪'}</title></svelte:head>
<svelte:window on:hashchange={close} on:keydown={handleKey} />
{#if !overlay}
  {#if searching}<FindPage close={() => (searching = false)} />{/if}
  <a
    href="#content"
    class="skip"
    on:click|preventDefault={() => document.querySelector('main')?.focus()}
  >
    本文へ移動
  </a>
  <header>
    <div class="shell top">
      <a href="#/" class="logo" aria-label="QK++ ホーム">QK<span>++</span></a>
      <nav class="wide" aria-label="メインメニュー">
        {#each nav as [path, label]}<a
            aria-current={active === path ? 'page' : undefined}
            href={'#/' + path}
          >
            {label}
          </a>{/each}
      </nav>
      <div class="account">
        <button
          class="bare search-pages"
          aria-label="機能を探す"
          title={$prefs.findShortcut ? '機能を探す（Ctrl / ⌘ + K）' : '機能を探す'}
          on:click={findPage}
        >
          <Search size={20} />
        </button>
        <a
          href="#/notices"
          class="action"
          aria-label={'通知 未読' + $me.unread + '件'}
          title="通知"
        >
          <Bell size={20} />{#if $me.unread}<span class="dot"></span>{/if}
        </a>
        <a href="#/settings" class="action" aria-label="設定" title="設定">
          <Settings size={20} />
        </a>
        {#if $me.guest}
          <a class="signin" href="#/user/login"><UserRound size={20} />ログイン</a>
        {:else}
          <a href="#/user" class="profile" aria-label={$me.name + 'のプロフィール'}>
            <Avatar user={$me} size={32} /><span>{$me.name}</span>
          </a>
        {/if}
        <button
          class="bare mobile"
          aria-label={menu ? 'メニューを閉じる' : 'メニューを開く'}
          aria-expanded={menu}
          on:click={() => (menu = !menu)}
        >
          {#if menu}<X size={24} />{:else}<Menu size={24} />{/if}
        </button>
      </div>
    </div>
    {#if menu}
      <nav class="mobile shell drawer" aria-label="メニュー">
        <button class="link" on:click={findPage}><Search size={16} />機能を探す</button>
        {#each [...nav, ...extras] as [path, label]}<a
            href={'#/' + path}
            on:click={close}
            aria-current={section === path ? 'page' : undefined}
          >
            {label}
          </a>{/each}
      </nav>
    {/if}
  </header>
  {#if !$online && $ready}
    <div class="connection">
      オフラインです。端末での素数判定を使えます。<button class="link" on:click={connect}>
        再接続
      </button>
    </div>
  {/if}
{/if}
<main id="content" class:shell={!overlay} class:overlay tabindex="-1">
  <svelte:boundary>
    {#if !section}
      {#key $identityVersion}<Home />{/key}
    {:else if !$ready}
      <p class="empty" role="status">接続しています。</p>
    {:else if page}
      {#await page}
        <p class="empty" role="status">読み込み中…</p>
      {:then component}
        {#key $identityVersion + (section === 'rules' || section === 'presets' ? $route.join('/') : '')}<svelte:component
            this={component.default}
          />{/key}
      {:catch}
        <p class="error">画面を読み込めませんでした。接続を確認してください。</p>
        <button on:click={() => location.reload()}>再読み込み</button>
      {/await}
    {:else}
      <h1>ページが見つかりません</h1>
      <a href="#/">ホームに戻る</a>
    {/if}
    {#snippet failed(_error, reset)}
      <p class="error">画面を表示できませんでした。再読み込みしてください。</p>
      <button on:click={reset}>もう一度試す</button>
    {/snippet}
  </svelte:boundary>
</main>
{#if !overlay && !['room', 'watch', 'replay'].includes(section)}
  <footer>
    <div class="shell foot">
      <a class="logo" href="#/">QK<span>++</span></a>
      <nav aria-label="関連ページ">
        <a href="#/learn/tutorial">遊び方</a>
        <a href="#/guide">使い方</a>
        <a href="#/events">大会</a>
        <a href="#/history">対局履歴</a>
        <a href="#/rules">ルールとプリセット</a>
        <a href="#/clubs">クラブ</a>
        <a href="#/user">ユーザー</a>
      </nav>
    </div>
  </footer>
{/if}
{#if $modalNumber}
  {#key $modalNumber}<NumberDialog number={$modalNumber} />{/key}
{/if}
{#if $banner && !overlay}
  <div role="status" class="toast" class:failure={$banner.error}>
    <span>{$banner.message}</span>
    {#if $banner.path}<button class="bare" on:click={() => go($banner?.path || '/')}>
        開く
      </button>{/if}
    <button class="bare" on:click={() => banner.set(null)} aria-label="閉じる">
      <X size={20} />
    </button>
  </div>
{/if}

<style>
  .shell {
    width: min(100%, 1224px);
    padding-inline: 32px;
    margin-inline: auto;
  }
  header {
    border-bottom: 2px solid var(--line);
    background: var(--bg);
  }
  .top,
  .foot {
    display: flex;
    gap: clamp(12px, calc(8vw - 3rem), 48px);
    align-items: center;
  }
  .top {
    min-height: 72px;
    padding-inline: clamp(8px, calc(16vw - 5.5rem), 32px);
  }
  .logo {
    color: var(--accent);
    text-decoration: none;
    font-size: 2rem;
    line-height: 1;
    font-weight: 700;
    letter-spacing: -0.075em;
    display: inline-flex;
    align-items: center;
    flex: none;
  }
  .logo span {
    font-size: 0.78em;
    letter-spacing: -0.08em;
    margin-left: 4px;
  }
  .wide {
    display: flex;
    gap: clamp(8px, calc(4vw - 1rem), 32px);
    align-self: stretch;
    margin-bottom: -2px;
  }
  nav a,
  .action,
  .signin,
  .profile {
    color: var(--text);
    text-decoration: none;
    font-weight: 700;
    display: flex;
    align-items: center;
    min-height: 44px;
    gap: 8px;
  }
  .wide a {
    border-bottom: 4px solid transparent;
    padding-top: 4px;
    white-space: nowrap;
  }
  nav a:hover,
  nav a[aria-current],
  .account a:hover {
    color: var(--accent);
  }
  .wide a[aria-current] {
    border-color: var(--accent);
  }
  .account {
    display: flex;
    align-items: center;
    margin-left: auto;
    gap: 4px;
    min-width: 0;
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
  .profile span {
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 10em;
  }
  .action,
  .account button {
    justify-content: center;
    width: 40px;
    min-height: 44px;
    position: relative;
    flex: none;
  }
  .dot {
    position: absolute;
    top: 8px;
    right: 4px;
    width: 12px;
    height: 12px;
    border-radius: 50%;
    background: var(--tertiary);
    border: 2px solid var(--bg);
  }
  .mobile {
    display: none;
  }
  main.shell {
    padding-block: 32px 48px;
    min-height: calc(100dvh - 180px);
  }
  main:focus {
    outline: none;
  }
  main.overlay {
    padding: 0;
    min-height: 0;
  }
  footer {
    border-top: 2px solid var(--line);
    padding-block: 24px;
  }
  .foot {
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 16px;
  }
  .foot .logo {
    font-size: var(--lg);
    color: var(--muted);
  }
  footer nav {
    display: flex;
    gap: 4px 24px;
    flex-wrap: wrap;
  }
  footer nav a {
    font-size: var(--sm);
    color: var(--muted);
    font-weight: 400;
  }
  .toast {
    position: fixed;
    bottom: 24px;
    left: 50%;
    transform: translateX(-50%);
    background: var(--text);
    color: var(--bg);
    display: flex;
    gap: 16px;
    align-items: center;
    max-width: calc(100% - 32px);
    width: max-content;
    padding: 12px 16px;
    border-radius: var(--radius);
    font-size: var(--sm);
    z-index: 100;
  }
  .toast.failure {
    background: var(--error);
  }
  .toast button {
    color: inherit;
  }
  .connection {
    background: var(--surface);
    padding: 8px 16px;
    text-align: center;
    font-size: var(--sm);
  }
  .skip {
    position: fixed;
    top: -80px;
    left: 16px;
    background: var(--bg);
    padding: 12px;
    z-index: 1;
  }
  .skip:not(:focus) {
    clip-path: inset(50%);
  }
  .skip:focus {
    top: 8px;
  }
  @media (max-width: 767px) {
    .search-pages {
      display: none;
    }
    .shell {
      padding-inline: 16px;
    }
    main.shell {
      padding-block: 16px 32px;
    }
    .top {
      min-height: 60px;
      gap: 4px;
    }
    .top .logo {
      font-size: var(--xl);
    }
    .mobile {
      display: inline-flex;
    }
    .drawer {
      display: grid;
      grid-template-columns: 1fr 1fr;
      gap: 4px 16px;
      padding-block: 8px 16px;
    }
    .wide,
    .profile span,
    .signin :global(svg) {
      display: none;
    }
    .signin,
    .profile {
      margin-left: 0;
    }
    .signin {
      border: 0;
      padding: 4px;
    }
    .account {
      gap: 0;
    }
    .action,
    .account button {
      width: 36px;
    }
    .foot {
      gap: 8px;
    }
    footer nav {
      gap: 4px 16px;
    }
  }
  @media print {
    header,
    footer,
    .connection,
    .toast,
    .skip {
      display: none;
    }
    main.shell {
      padding: 0;
      max-width: none;
    }
  }
</style>
