<script lang="ts">
  import { copyToClipboard } from './browser'
  import {
    me,
    account,
    traqAuthUrl,
    traqEnabled,
    prefs,
    call,
    go,
    route,
    ready,
    toast,
    numberInfo,
  } from './app'
  import { query, mutate } from './query'
  import Trend from './stats/Trend.svelte'
  import { ratingGroups } from './stats/model'
  import { rankedHistory } from './stats/find'
  import Avatar from './Avatar.svelte'
  import { iconTypes, prepareIcon } from './icon'
  import UserHeader from './UserHeader.svelte'
  import AdminSeed from './AdminSeed.svelte'
  import { create } from './play/api'
  import { presets, type Preset } from './rules/types'
  import { Search } from '@lucide/svelte'

  let email = $state(''),
    password = $state(''),
    newPassword = $state(''),
    deletePassword = $state(''),
    handle = $state(''),
    name = $state(''),
    favorite = $state(''),
    bio = $state(''),
    icon = $state('')
  let iconFile = $state<HTMLInputElement>()!
  let pendingIcon = $state<Awaited<ReturnType<typeof prepareIcon>> | null>()
  let readingIcon = $state(false)
  const iconUrl = $derived(pendingIcon === undefined ? $me.iconUrl : pendingIcon?.preview)
  let error = $state('')
  let saving = $state(false)
  let initialized = $state('')
  let terms = $state(false)
  let filter = $state('all')
  let search = $state('')
  let q = $state('')
  let privacy: Record<string, string> = $state({
    profile: 'public',
    book: 'public',
    history: 'public',
    online: 'friends',
  })
  const scopes = [
    ['profile', 'プロフィール'],
    ['book', '図鑑'],
    ['history', '対局履歴'],
    ['online', 'オンライン状態'],
  ]
  const pages = ['login', 'register', 'edit', 'privacy', 'settings', 'search', 'friends', 'admin']
  const section = $derived($route[1] || '')
  const registering = $derived(section === 'register')
  const emailLogin = $derived(section === 'login' && $route[2] === 'email')
  const publicHandle = $derived(pages.includes(section) ? '' : section)
  const mine = $derived(!publicHandle || publicHandle === $me.handle)
  const pageKey = $derived($me.id + '/' + $route.join('/'))
  $effect(() => {
    if ($ready && initialized !== pageKey) {
      initialized = pageKey
      name = $me.name === 'ゲスト' ? '' : $me.name
      email = $me.email || ''
      favorite = $me.favorite || ''
      icon = $me.icon || ''
      pendingIcon = undefined
      readingIcon = false
      bio = $me.bio || ''
      password = newPassword = deletePassword = error = ''
      if ($route[2] === 'traq-error') {
        error =
          section === 'settings'
            ? '退会できませんでした。登録時と同じtraQアカウントで認証してください。'
            : 'traQでのログインが完了しませんでした。もう一度お試しください。'
      }
      terms = false
      privacy = {
        profile: 'public',
        book: 'public',
        history: 'public',
        online: 'friends',
        ...$me.privacy,
      }
    }
  })
  const browsing = $derived(!pages.includes(section) || ['login', 'register'].includes(section))
  const person = $derived(query('users.profile', { handle: publicHandle }, browsing))
  const contacts = $derived(query<any[]>('users.search', { filter, q }, section === 'search'))
  const current = $derived($person.data)
  const profile = $derived(current?.profile)
  const hasRatedGames = $derived(!!profile?.ratedGames)
  const history = $derived(rankedHistory(publicHandle, hasRatedGames))
  async function copyText(value: string, message: string) {
    if (await copyToClipboard(value)) toast(message)
    else toast('コピーできませんでした。ブラウザの権限を確認してください。', true)
  }

  async function auth(action: string) {
    if (saving) return
    error = ''
    saving = true
    try {
      if (action === 'traq' || action === 'traqDelete') {
        location.assign(await traqAuthUrl(action === 'traq' ? 'login' : 'delete'))
        saving = false
        return
      }
      const fields: Record<string, object> = {
        register: { email, password, handle, name, prefs: $prefs },
        login: { email, password },
        logout: {},
        change: { email, password, ...(newPassword ? { newPassword } : {}) },
        delete: { password: deletePassword },
      }
      const user = await account(action, fields[action])
      me.set(user)
      password = newPassword = deletePassword = ''
      const destination = action === 'register' || action === 'change' ? '#/user' : '#/'
      location.replace(location.pathname + location.search + destination)
      location.reload()
    } catch (e) {
      error = (e as Error).message
      saving = false
    }
  }
  async function chooseIcon(input: HTMLInputElement) {
    const file = input.files?.[0]
    if (!file || readingIcon || saving) return
    input.value = ''
    error = ''
    readingIcon = true
    try {
      const image = await prepareIcon(file)
      if (input.isConnected) pendingIcon = image
    } catch (e) {
      if (input.isConnected) error = (e as Error).message
    } finally {
      if (input.isConnected) readingIcon = false
    }
  }
  async function edit() {
    if (saving || readingIcon) return
    error = ''
    saving = true
    try {
      if (section === 'privacy') await call('users.privacy', privacy)
      else
        await call('users.edit', {
          name,
          icon,
          favorite,
          bio,
          iconRgba: pendingIcon && pendingIcon.rgba,
        })
      me.set(await call('me'))
      go('/user')
      toast('保存しました。')
    } catch (e) {
      error = (e as Error).message
    } finally {
      saving = false
    }
  }
  async function invite(uid: string) {
    try {
      await create({ invite: uid })
    } catch (e) {
      toast((e as Error).message, true)
    }
  }
  async function follow(p: any) {
    await mutate('users.follow', { id: p.id, follow: !p.following })
  }
</script>

{#if !$ready}
  <p class="empty">接続しています。</p>
{:else if $me.guest && mine && section !== 'search'}
  <div class="login page">
    <h1>
      {registering
        ? 'メールアドレスで新規登録'
        : emailLogin
          ? 'メールアドレスでログイン'
          : 'ログイン'}
    </h1>
    {#if !registering}
      <p class="warning">
        QK++はベータ版です。ベータ版のデータは正式版に引き継がれない可能性があります。
      </p>
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    {#if !emailLogin && !registering}
      <div class="stack methods">
        {#if $traqEnabled}
          <button disabled={saving} onclick={() => auth('traq')}>
            <img src="/traq-logo.svg" alt="" width="24" height="22" />traQでログイン
          </button>
        {/if}
        <button disabled={saving} onclick={() => go('/user/login/email')}>
          メールアドレスでログイン
        </button>
        <button disabled={saving} onclick={() => go('/user/register')}>
          メールアドレスで新規登録
        </button>
      </div>
    {:else}
      <form
        class="stack"
        onsubmit={(event) => {
          event.preventDefault()
          auth(section)
        }}
      >
        {#if registering}
          <small>今日のゲスト対局と図鑑の記録を引き継ぎます。</small>
          <label class="field">
            表示名<input required maxlength="24" bind:value={name} autocomplete="nickname" />
          </label>
          <label class="field">
            ユーザーID<input
              required
              minlength="3"
              maxlength="24"
              pattern="[A-Za-z0-9]+"
              bind:value={handle}
              autocomplete="username"
              placeholder="英数字3〜24文字"
            />
          </label>
          <small class="muted">IDは小文字で保存されます。登録後は変更できません。</small>
        {/if}
        <label class="field">
          メールアドレス<input
            required
            type="email"
            maxlength="254"
            bind:value={email}
            autocomplete="email"
          />
        </label>
        <label class="field">
          パスワード<input
            required
            type="password"
            minlength={registering ? 10 : 1}
            bind:value={password}
            autocomplete={registering ? 'new-password' : 'current-password'}
          />
        </label>
        {#if registering}
          <small class="muted">
            10文字以上で設定してください。メールでの再発行はできません。レート戦の結果、ランキング、大会成績、新種発見者の名前は公開されます。
          </small>
        {/if}
        <button type="submit" class="primary" disabled={saving}>
          {saving ? '処理中…' : registering ? '登録する' : 'ログイン'}
        </button>
      </form>
      <a href="#/user/login">ログイン方法の選択に戻る</a>
    {/if}
  </div>
{:else}
  <div class="page">
    <UserHeader {mine} active={browsing ? 'user' : 'user/' + section} />
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    {#if section === 'admin'}
      {#if $me.admin}
        <section class="form stack"><AdminSeed /></section>
      {:else}
        <p>このページは管理者だけが利用できます。</p>
      {/if}
    {:else if section === 'edit'}
      <form
        class="form stack"
        onsubmit={(event) => {
          event.preventDefault()
          edit()
        }}
      >
        <fieldset>
          <legend>アイコン</legend>
          <div class="icon-editor">
            <Avatar user={{ icon, name, iconUrl }} size={64} />
            <div class="row">
              <input
                type="file"
                hidden
                accept={iconTypes.join(',')}
                aria-label="アイコン画像"
                bind:this={iconFile}
                onchange={(event) => chooseIcon(event.currentTarget)}
              />
              <button
                type="button"
                disabled={saving || readingIcon}
                onclick={() => iconFile.click()}
                aria-describedby="icon-help"
              >
                {readingIcon ? '読み込み中…' : iconUrl ? '画像を変更' : '画像を選ぶ'}
              </button>
              {#if iconUrl}
                <button
                  type="button"
                  disabled={saving || readingIcon}
                  onclick={() => {
                    pendingIcon = null
                    error = ''
                  }}
                >
                  画像を外す
                </button>
              {/if}
            </div>
          </div>
          <small class="muted" id="icon-help">
            PNG・JPEG・WebP（5MB以内）の中央を正方形に切り抜きます。アイコンはプロフィールを非公開にしても表示されます。
          </small>
        </fieldset>
        <div class="form-grid">
          <label class="field">
            表示名<input bind:value={name} required maxlength="24" autocomplete="nickname" />
          </label>
          {#if !iconUrl}
            <label class="field">
              文字アイコン（2文字以内）<input
                bind:value={icon}
                maxlength="2"
                placeholder="表示名の頭文字"
              />
            </label>
          {/if}
        </div>
        <label class="field">
          推し素数<input
            inputmode="numeric"
            pattern="[0-9]+"
            maxlength="120"
            bind:value={favorite}
            placeholder="1213"
          />
        </label>
        <label class="field">
          自己紹介<textarea rows="4" bind:value={bio} maxlength="240"></textarea>
        </label>
        <div class="row">
          <button class="primary" disabled={saving || readingIcon}>保存</button><a
            class="button"
            href="#/user"
          >
            キャンセル
          </a>
        </div>
      </form>
    {:else if section === 'privacy'}
      <form
        class="form stack"
        onsubmit={(event) => {
          event.preventDefault()
          edit()
        }}
      >
        <p>レート戦の結果、ランキング、大会成績、新種発見者の名前は常に公開されます。</p>
        {#each scopes as [key, label]}
          <label class="spread">
            <b>{label}</b><select bind:value={privacy[key]}>
              {#if key !== 'online'}<option value="public">全体</option>{/if}
              <option value="friends">フレンドのみ</option><option value="private">自分のみ</option>
            </select>
          </label>
        {/each}
        <div><button class="primary" disabled={saving}>保存</button></div>
      </form>
    {:else if section === 'settings'}
      <section class="form page">
        <div class="spread">
          <div><strong>{$me.name}</strong>　@{$me.handle}</div>
          <button onclick={() => auth('logout')} disabled={saving}>ログアウト</button>
        </div>
        <section>
          <h2>アカウントの内部ID</h2>
          <div class="row">
            <code>{$me.id}</code>
            <button onclick={() => copyText($me.id, '内部IDをコピーしました。')}>コピー</button>
          </div>
        </section>
        {#if $me.traq}
          <p>traQでログインしています。</p>
        {:else}
          <form
            class="stack"
            onsubmit={(event) => {
              event.preventDefault()
              auth('change')
            }}
          >
            <label class="field">
              メールアドレス<input type="email" required bind:value={email} autocomplete="email" />
            </label>
            <label class="field">
              新しいパスワード<input
                type="password"
                minlength="10"
                autocomplete="new-password"
                bind:value={newPassword}
                placeholder="変更する場合のみ10文字以上"
              />
            </label>
            <label class="field">
              現在のパスワード<input
                type="password"
                required
                autocomplete="current-password"
                bind:value={password}
              />
            </label>
            <small class="muted">変更すると他の端末からログアウトします。</small>
            <div><button class="primary" disabled={saving}>変更を保存</button></div>
          </form>
        {/if}
        <details>
          <summary class="error">退会する</summary>
          <div class="panel stack">
            <p>退会は取り消せません。対局記録や発見者名は「退会したユーザー」として残ります。</p>
            <label class="check">
              <input type="checkbox" bind:checked={terms} />退会してアカウントを削除します
            </label>
            {#if $me.traq}
              <p>登録時と同じtraQアカウントで認証すると、退会が確定します。</p>
              <button class="danger" disabled={!terms || saving} onclick={() => auth('traqDelete')}>
                traQで認証して退会
              </button>
            {:else}
              <label class="field">
                パスワードの確認<input
                  type="password"
                  bind:value={deletePassword}
                  autocomplete="current-password"
                />
              </label>
              <button
                class="danger"
                disabled={!terms || !deletePassword || saving}
                onclick={() => auth('delete')}
              >
                退会を確定
              </button>
            {/if}
          </div>
        </details>
      </section>
    {:else if section === 'search'}
      <form
        class="row"
        onsubmit={(event) => {
          event.preventDefault()
          q = search
        }}
      >
        <input
          type="search"
          placeholder="表示名またはID"
          aria-label="ユーザー検索"
          bind:value={search}
        />
        <button class="primary"><Search size={16} />検索</button>
      </form>
      {#if !$me.guest}
        <div class="row">
          {#each [['all', '全体'], ['friends', 'フレンド'], ['following', 'フォロー中'], ['followers', 'フォロワー']] as [value, label]}
            <button class:active={filter === value} onclick={() => (filter = value)}>
              {label}
            </button>
          {/each}
        </div>
        <small class="muted">
          相互フォローでフレンドになります。フレンドとは通信対局を申し込めます。
        </small>
      {/if}
      {#each $contacts.data || [] as p}
        <div class="spread">
          <a class="row person" href={'#/user/' + p.handle}>
            <Avatar user={p} /><b>{p.name}</b><small class="muted">@{p.handle}</small>
          </a>
          <div class="row">
            {#if p.online}<span class="accent">オンライン</span>{/if}
            {#if p.friend}<button onclick={() => invite(p.id)}>通信対局</button>{/if}
            {#if !$me.guest}<button onclick={() => follow(p)}>
                {p.following ? 'フォロー解除' : 'フォロー'}
              </button>{/if}
          </div>
        </div>
      {:else}<p class="empty">該当するユーザーはいません。</p>{/each}
    {:else if current}
      <div class="spread">
        <div class="row">
          <Avatar user={current} size={64} />
          <div>
            <h2>{current.name}</h2>
            <small class="muted">@{current.handle}</small>
          </div>
          {#if current.online && !mine}<span class="tag accent">オンライン</span>{/if}
        </div>
        {#if mine}
          <button
            onclick={() =>
              copyText(
                location.origin + location.pathname + '#/user/' + current.handle,
                'プロフィールのリンクをコピーしました。',
              )}
          >
            リンクをコピー
          </button>
        {:else if !$me.guest}
          <div class="row">
            {#if current.friend}<button onclick={() => invite(current.id)}>通信対局</button>{/if}
            <button class:primary={!current.following} onclick={() => follow(current)}>
              {current.following ? 'フォロー解除' : 'フォロー'}
            </button>
          </div>
        {/if}
      </div>
      {#if profile}
        {#if current.bio}<p class="bio">{current.bio}</p>{/if}
        {#if current.favorite}<div class="row">
            推し素数 <button class="link number" onclick={() => numberInfo(current.favorite)}>
              {current.favorite}
            </button>
          </div>{/if}
        <div class="metrics panel">
          {#each [['段級位', profile.rank], ['標準・2人戦', profile.standard], ['実戦で出した素数', profile.count + '種類'], ['新種発見', profile.discoveries + '種類'], ['対局数', profile.games + '局'], ['勝利', profile.wins + '局']] as [label, n]}
            <div>
              <small class="muted">{label}</small>
              <strong class="num metric-value">{n}</strong>
            </div>
          {/each}
        </div>
        <div class="stack">
          <h2>レート</h2>
          {#if profile.ratings}
            <div class="scroll">
              <table>
                <thead><tr><th>ルール</th><th>区分</th><th>レート</th><th>対局数</th></tr></thead>
                <tbody>
                  {#each Object.entries(profile.ratings as Record<string, { rating: number; games: number }>) as [key, value]}
                    {@const [preset, group] = key.split(':')}
                    <tr>
                      <td>{presets[preset as Preset]}</td><td>{ratingGroups[group]}</td>
                      <td>{Math.round(value.rating)}</td><td>{value.games}</td>
                    </tr>
                  {/each}
                </tbody>
              </table>
            </div>
          {:else}<p class="muted">
              レート戦の記録はまだありません。各区分で5局指すと段級位が付きます。
            </p>{/if}
          {#if $history.error}
            <p class="error">{$history.error}</p>
          {:else if $history.data?.length}
            <Trend history={$history.data} compact />
          {/if}
          <h2>獲得した実績</h2>
          <div class="row">
            {#each Object.keys(profile.awards || {}) as badge}<span class="tag">{badge}</span>
            {:else}<small class="muted">まだ実績がありません。</small>{/each}
            {#if mine}<a href="#/stats/awards">実績一覧</a>{/if}
          </div>
          {#if mine && profile.rank !== '未認定'}<a href="#/stats/certificate">
              段級位の免状
            </a>{/if}
        </div>
      {:else}<p class="muted">プロフィールは非公開です。</p>{/if}
      <div class="row">
        {#if current.book}<a class="button" href={'#/stats/book/' + current.handle}>
            図鑑を見る
          </a>{/if}
        <a class="button" href={'#/history/user/' + current.handle}>
          {current.history ? '対局履歴' : 'レート戦の結果'}
        </a>
      </div>
    {:else if $person.error}<p class="error">{$person.error}</p>
    {:else}<p class="empty">読み込み中…</p>{/if}
  </div>
{/if}

<style>
  .login {
    max-width: 456px;
    margin: 0 auto;
  }
  .methods button {
    font-size: var(--md);
    min-height: 48px;
  }
  :global([data-theme='dark']) .methods img {
    filter: brightness(1.7);
  }
  .form {
    max-width: 640px;
  }
  .icon-editor {
    display: grid;
    grid-template-columns: auto 1fr;
    align-items: center;
    gap: 16px;
    margin-bottom: 8px;
  }
  .form select {
    width: auto;
    min-width: 152px;
  }
  .metrics {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(136px, 100%), 1fr));
    gap: 16px;
  }
  .metric-value {
    display: block;
    font-size: var(--lg);
    line-height: 1.4;
  }
  input[type='search'] {
    flex: 1;
  }
  .person {
    color: var(--text);
    text-decoration: none;
  }
  .person:hover {
    color: var(--accent);
  }
  button.active {
    background: var(--subtle);
    border-color: var(--accent);
    color: var(--accent);
  }
  .bio {
    white-space: pre-wrap;
  }
</style>
