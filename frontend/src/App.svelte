<script lang="ts">
  import { Bell, Settings, X, Menu, UserRound, Search } from '@lucide/svelte'
  import {
    banner,
    route,
    prefs,
    me,
    online,
    ready,
    feedbackOpen,
    modalNumber,
    connect,
    go,
    identityVersion,
  } from './app'
  import {
    destinations,
    isUnknownLesson,
    navigation,
    footerPages,
    settingsPages,
    userTabs,
  } from './destinations'
  import { unread } from './notices'
  import HeaderLink from './HeaderLink.svelte'
  import Avatar from './Avatar.svelte'
  import Home from './Home.svelte'
  import TraqLogin from './TraqLogin.svelte'
  import Feedback from './Feedback.svelte'
  import NumberDialog from './NumberDialog.svelte'
  import FindPage from './FindPage.svelte'

  const play = () => import('./play/Play.svelte')
  const numbers = () => import('./numbers/Numbers.svelte')
  const routes: Record<string, () => Promise<{ default: import('svelte').Component }>> = {
    play,
    guide: () => import('./Guide.svelte'),
    licenses: () => import('./Licenses.svelte'),
    room: play,
    watch: play,
    overlay: play,
    replay: play,
    math: numbers,
    rules: () => import('./rules/events/Editor.svelte'),
    bots: () => import('./play/BotPage.svelte'),
    user: () => import('./User.svelte'),
    'feedback/admin': () => import('./FeedbackList.svelte'),
    clubs: () => import('./Clubs.svelte'),
    settings: () => import('./Settings.svelte'),
    notices: () => import('./Notices.svelte'),
    stats: () => import('./stats/Stats.svelte'),
    history: () => import('./History.svelte'),
    events: () => import('./Events.svelte'),
  }
  let expanded = $state<string>()
  let menu = $state(false)
  let menuButton = $state<HTMLButtonElement>()!
  let searching = $state(false)
  function findPage() {
    close()
    searching = true
  }
  const section = $derived($route[0])
  const active = $derived(
    ['room', 'watch', 'replay', 'events', 'history', 'rules', 'bots'].includes(section)
      ? 'play'
      : section,
  )
  const overlay = $derived(section === 'overlay')
  $effect(() => {
    document.body.classList.toggle('overlay', overlay)
  })
  // Numbers handles both routes. Re-importing it on a change between them
  // would mount it twice and consume a pending score sheet on the first mount.
  const subpage = $derived(section + '/' + $route[1])
  const traqLogin = $derived(
    subpage === 'user/login' && $route[2] === 'traq' && $route.length === 3,
  )
  const pageId = $derived(
    isUnknownLesson($route)
      ? ''
      : Object.hasOwn(routes, subpage)
        ? subpage
        : section === 'learn'
          ? 'math'
          : section,
  )
  const page = $derived(!traqLogin && Object.hasOwn(routes, pageId) ? routes[pageId]() : undefined)
  const night = $derived(pageId === 'stats' && $route[1] === 'sky')
  const title = $derived(
    section === 'settings'
      ? '設定'
      : pageId === 'feedback/admin'
        ? 'フィードバック一覧'
        : ([...navigation, ...destinations].find(
            (item) => item.path === (subpage === 'guide/bot-sdk' ? subpage : section),
          )?.name ?? '素数大富豪'),
  )
  function close() {
    expanded = undefined
    menu = false
  }
  function handleKey(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      if (menu) menuButton.focus()
      close()
    }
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
<svelte:window onhashchange={close} onkeydown={handleKey} />
{#snippet logo(size: number)}
  <a href="#/" class="logo">
    <img src="/icon.svg" width={size} height={size} alt="QK++ ホーム" />
  </a>
{/snippet}

{#if !overlay}
  {#if searching}<FindPage close={() => (searching = false)} />{/if}
  <a
    href="#content"
    class="skip"
    onclick={(event) => {
      event.preventDefault()
      document.querySelector('main')?.focus()
    }}
  >
    本文へ移動
  </a>
  <header>
    <div class="shell top">
      {@render logo(44)}
      <nav class="wide" aria-label="メインメニュー">
        {#each navigation as item}
          <HeaderLink {...item} active={active === item.path} bind:expanded />
        {/each}
      </nav>
      <div class="account">
        <button
          class="bare search-pages"
          aria-label="機能を探す"
          title={$prefs.findShortcut ? '機能を探す（Ctrl / ⌘ + K）' : '機能を探す'}
          onclick={findPage}
        >
          <Search size={20} />
        </button>
        <HeaderLink path="notices" kind="action" name={'通知 未読' + $unread + '件'} bind:expanded>
          <Bell size={20} />{#if $unread}<span class="dot"></span>{/if}
        </HeaderLink>
        <HeaderLink path="settings" kind="action" name="設定" pages={settingsPages} bind:expanded>
          <Settings size={20} />
        </HeaderLink>
        {#if $me.guest}
          <HeaderLink
            path="user/login"
            kind="signin"
            name="ログイン"
            pages={[{ path: 'user/register', name: '新規登録' }]}
            bind:expanded
          >
            <UserRound size={20} />ログイン
          </HeaderLink>
        {:else}
          <HeaderLink
            path="user"
            kind="profile"
            name={$me.name + 'のプロフィール'}
            pages={userTabs($me.admin)}
            bind:expanded
          >
            <Avatar user={$me} size={32} /><span class="username">{$me.name}</span>
          </HeaderLink>
        {/if}
        <button
          bind:this={menuButton}
          class="bare mobile"
          aria-label={menu ? 'メニューを閉じる' : 'メニューを開く'}
          aria-expanded={menu}
          onclick={() => (menu = !menu)}
        >
          {#if menu}<X size={24} />{:else}<Menu size={24} />{/if}
        </button>
      </div>
    </div>
    {#if menu}
      <nav class="mobile shell drawer" aria-label="メニュー">
        <button class="link" onclick={findPage}><Search size={16} />機能を探す</button>
        {#each navigation as item}
          <div class="group">
            <a
              href={'#/' + item.path}
              onclick={close}
              aria-current={active === item.path ? 'page' : undefined}
            >
              {item.name}
            </a>
            <div class="children">
              {#each item.pages as child}
                <a href={'#/' + child.path} onclick={close}>{child.name}</a>
              {/each}
            </div>
          </div>
        {/each}
        <div class="group children">
          <a href="#/user" onclick={close}>ユーザー</a>
          <a href="#/settings" onclick={close}>設定</a>
          <a href="#/notices" onclick={close}>通知</a>
        </div>
      </nav>
    {/if}
  </header>
  {#if !$online && $ready}
    <div class="connection">
      オフラインです。端末での素数判定を使えます。<button class="link" onclick={connect}>
        再接続
      </button>
    </div>
  {/if}
{/if}
<main id="content" class:shell={!overlay} class:overlay class:night tabindex="-1">
  <svelte:boundary>
    {#if !section}
      {#key $identityVersion}<Home />{/key}
    {:else if traqLogin && ($me.id || $ready)}
      <TraqLogin />
    {:else if !$ready}
      <p class="empty" role="status">接続しています。</p>
    {:else if page}
      {#await page}
        <p class="empty" role="status">読み込み中…</p>
      {:then component}
        {#key $identityVersion + (['rules', 'bots'].includes(section) ? $route.join('/') : '')}<component.default
          />{/key}
      {:catch}
        <p class="error">画面を読み込めませんでした。接続を確認してください。</p>
        <button onclick={() => location.reload()}>再読み込み</button>
      {/await}
    {:else}
      <h1>ページが見つかりません</h1>
      <a href="#/">ホームに戻る</a>
    {/if}
    {#snippet failed(_error, reset)}
      <p class="error">画面を表示できませんでした。再読み込みしてください。</p>
      <button onclick={reset}>もう一度試す</button>
    {/snippet}
  </svelte:boundary>
</main>
{#if !overlay && !night && !['room', 'watch', 'replay'].includes(section)}
  <footer>
    <div class="shell foot">
      {@render logo(32)}
      <nav aria-label="関連ページ">
        {#each footerPages as item}
          <a href={'#/' + item.path}>{item.name}</a>
        {/each}
        <button class="link" aria-haspopup="dialog" onclick={() => feedbackOpen.set(true)}>
          フィードバック
        </button>
      </nav>
    </div>
  </footer>
{/if}
{#if $feedbackOpen}
  <Feedback />
{/if}
{#if $modalNumber}
  {#key $modalNumber}<NumberDialog number={$modalNumber} />{/key}
{/if}
{#if $banner && !overlay}
  <div role="status" class="toast" class:failure={$banner.error}>
    <span>{$banner.message}</span>
    {#if $banner.path}<button class="bare" onclick={() => go($banner?.path || '/')}>
        開く
      </button>{/if}
    <button class="bare" onclick={() => banner.set(null)} aria-label="閉じる">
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
  .top {
    display: flex;
    gap: clamp(12px, calc(8vw - 3rem), 48px);
    align-items: center;
    min-height: 72px;
    padding-inline: clamp(8px, calc(16vw - 5.5rem), 32px);
  }
  .logo {
    display: flex;
    flex: none;
  }
  .wide {
    display: flex;
    gap: clamp(8px, calc(4vw - 1rem), 32px);
    align-self: stretch;
    margin-bottom: -2px;
  }
  .account {
    display: flex;
    align-items: center;
    margin-left: auto;
    gap: 4px;
    min-width: 0;
  }
  .username {
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 10em;
  }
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
  :global(#app):has(> main.night) {
    display: flex;
    flex-direction: column;
    min-height: 100dvh;
    container-type: inline-size;
  }
  main.shell.night {
    flex: 1;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    padding-block: 12px 0;
    min-height: 0;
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
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 16px;
  }
  footer nav {
    display: flex;
    gap: 4px 24px;
    flex-wrap: wrap;
  }
  footer nav a,
  footer nav button {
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
    .shell {
      padding-inline: 16px;
    }
    main.shell {
      padding-block: 16px 32px;
    }
    .foot {
      gap: 8px;
    }
    footer nav {
      gap: 4px 16px;
    }
  }
  @media (max-width: 767px), (hover: none) and (pointer: coarse) {
    .account .search-pages {
      display: none;
    }
    .top {
      min-height: 60px;
      gap: 4px;
    }
    .mobile {
      display: inline-flex;
    }
    .drawer {
      display: grid;
      justify-items: start;
      padding-block: 8px 16px;
    }
    .drawer button {
      min-height: 44px;
      gap: 8px;
    }
    .group {
      width: 100%;
      border-top: 2px solid var(--line);
    }
    .drawer a {
      display: flex;
      align-items: center;
      min-height: 44px;
      text-decoration: none;
      font-weight: 700;
      color: var(--text);
    }
    .drawer a[aria-current],
    .drawer a:hover {
      color: var(--accent);
    }
    .children {
      display: flex;
      flex-wrap: wrap;
      gap: 0 16px;
      font-size: var(--sm);
    }
    .children a {
      font-weight: 400;
    }
    .wide,
    .username,
    .account :global(.signin svg) {
      display: none;
    }
    .account {
      gap: 0;
    }
    .account button {
      width: 36px;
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
