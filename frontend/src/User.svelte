<script lang="ts">
  import { copyToClipboard } from './browser'
  import {
    me,
    account,
    authUrl,
    authConfig,
    requestCode,
    type Provider,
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
  const registering = $derived(section === 'register' && $authConfig.emailRegistration)
  const emailLogin = $derived(section === 'login' && $route[2] === 'email')
  const resetting = $derived(section === 'login' && $route[2] === 'reset' && $authConfig.mail)
  const providerName = { google: 'Google', x: 'X' }
  const linked = $derived($authConfig.providers.filter((p) => $me.providers.includes(p)))
  const needsProof = $derived(!$me.hasPassword && !$authConfig.confirmed)
  let code = $state('')
  let sentTo = $state('')
  const publicHandle = $derived(pages.includes(section) ? '' : section)
  const mine = $derived(!publicHandle || publicHandle === $me.handle)
  const pageKey = $derived($me.id + '/' + $route.join('/'))
  $effect(() => {
    if ($ready && initialized !== pageKey) {
      initialized = pageKey
      name = $me.name === 'ゲスト' ? '' : $me.name
      email = section === 'settings' ? $me.email || '' : ''
      favorite = $me.favorite || ''
      icon = $me.icon || ''
      pendingIcon = undefined
      readingIcon = false
      bio = $me.bio || ''
      password = newPassword = deletePassword = error = ''
      code = sentTo = ''
      if ($route[2] === 'auth-error') {
        error =
          section === 'settings'
            ? '認証が完了しませんでした。連携先とログイン中のアカウントを確認してください。'
            : 'ログインが完了しませんでした。もう一度お試しください。'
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

  async function sendCode() {
    if (saving) return
    error = code = sentTo = ''
    saving = true
    const recipient = email
    try {
      await requestCode(recipient, resetting)
      sentTo = recipient
    } catch (e) {
      error = (e as Error).message
    } finally {
      saving = false
    }
  }
  async function external(provider: Provider, action: 'login' | 'link' | 'confirm' | 'delete') {
    if (saving) return
    saving = true
    error = ''
    try {
      location.assign(await authUrl(provider, action, password))
    } catch (e) {
      error = (e as Error).message
    } finally {
      saving = false
    }
  }
  async function auth(action: string, provider?: Provider) {
    if (saving) return
    error = ''
    saving = true
    try {
      const fields: Record<string, object> = {
        register: { email, password, handle, name, code, prefs: $prefs },
        reset: { email, code, newPassword: password },
        unlink: { provider, password },
        login: { email, password },
        logout: {},
        change: { email, password, code, ...(newPassword ? { newPassword } : {}) },
        delete: { password: deletePassword },
      }
      const user = await account(action, fields[action])
      me.set(user)
      password = newPassword = deletePassword = ''
      const destination =
        action === 'reset'
          ? '#/user/login/email/reset-done'
          : action === 'unlink'
            ? '#/user/settings'
            : action === 'register' || action === 'change'
              ? '#/user'
              : '#/'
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

{#snippet verification()}
  <div class="stack">
    <div>
      <button type="button" disabled={saving || !email} onclick={sendCode}>
        {sentTo && sentTo === email ? '確認コードを再送' : '確認コードを送信'}
      </button>
    </div>
    {#if sentTo && sentTo === email}
      <small role="status">
        {resetting
          ? '確認済みのアドレスであればコードが届きます。'
          : '確認コードを送信しました。'}10分以内に入力してください。
      </small>
    {/if}
    <label class="field">
      確認コード<input
        required
        autocomplete="one-time-code"
        inputmode="numeric"
        pattern="[0-9]+"
        minlength="8"
        maxlength="8"
        placeholder="8桁の数字"
        bind:value={code}
      />
    </label>
  </div>
{/snippet}

{#if !$ready}
  <p class="empty">接続しています。</p>
{:else if $me.guest && mine && section !== 'search'}
  <div class="login page">
    <h1>
      {resetting
        ? 'パスワードの再設定'
        : registering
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
    {#if emailLogin && $route[3] === 'reset-done'}<p role="status">
        パスワードを再設定しました。新しいパスワードでログインしてください。
      </p>{/if}
    {#if !emailLogin && !registering && !resetting}
      {#if section === 'register'}
        <p>現在、メールアドレスでの新規登録はできません。管理者にお問い合わせください。</p>
      {/if}
      <div class="stack methods">
        {#each $authConfig.providers as provider}
          <button disabled={saving} onclick={() => external(provider, 'login')}>
            {providerName[provider]}でログイン
          </button>
        {/each}
        {#if $authConfig.providers.length}
          <small class="muted">
            初回は新しいアカウントを作成します。今のアカウントに追加する場合は、ログイン後に「アカウント」で連携してください。
          </small>
        {/if}
        <button disabled={saving} onclick={() => go('/user/login/email')}>
          メールアドレスでログイン
        </button>
        {#if $authConfig.emailRegistration}
          <button disabled={saving} onclick={() => go('/user/register')}>
            メールアドレスで新規登録
          </button>
        {/if}
      </div>
    {:else}
      <form
        class="stack"
        onsubmit={(event) => {
          event.preventDefault()
          auth(resetting ? 'reset' : section)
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
        {#if (registering && $authConfig.mail) || resetting}{@render verification()}{/if}
        <label class="field">
          {resetting ? '新しいパスワード' : 'パスワード'}<input
            required
            type="password"
            minlength={registering || resetting ? 10 : 1}
            bind:value={password}
            autocomplete={registering || resetting ? 'new-password' : 'current-password'}
          />
        </label>
        {#if registering}
          <small class="muted">
            10文字以上で設定してください。レート戦の結果、ランキング、大会成績、新種発見者の名前は公開されます。
          </small>
        {/if}
        <button type="submit" class="primary" disabled={saving}>
          {saving
            ? '処理中…'
            : resetting
              ? 'パスワードを再設定'
              : registering
                ? '登録する'
                : 'ログイン'}
        </button>
      </form>
      {#if emailLogin && $authConfig.mail}<a href="#/user/login/reset">パスワードを忘れた方</a>{/if}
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
        {#if !$me.hasPassword}
          <section class="stack">
            <h2>本人確認</h2>
            <small>
              {needsProof
                ? 'ログイン方法の追加・解除には本人確認が必要です。'
                : '本人確認が済みました。5分以内に操作してください。'}
            </small>
            <div class="row">
              {#each linked as provider}
                <button disabled={saving} onclick={() => external(provider, 'confirm')}>
                  {providerName[provider]}で本人確認
                </button>
              {/each}
            </div>
          </section>
        {/if}
        {#if $me.hasPassword}
          <label class="field">
            現在のパスワード<input
              type="password"
              required
              autocomplete="current-password"
              bind:value={password}
            />
          </label>
        {/if}
        {#if $authConfig.providers.length}
          <section class="stack">
            <h2>外部アカウント</h2>
            {#if $me.hasPassword}<small>
                連携・解除するには現在のパスワードを入力してください。
              </small>{/if}
            {#each $authConfig.providers as provider}
              <div class="spread">
                <strong>{providerName[provider]}</strong>
                {#if $me.providers.includes(provider)}
                  <button
                    disabled={saving || needsProof || (!$me.hasPassword && linked.length === 1)}
                    onclick={() => auth('unlink', provider)}
                  >
                    {providerName[provider]}の連携を解除
                  </button>
                {:else}
                  <button
                    disabled={saving || needsProof}
                    onclick={() => external(provider, 'link')}
                  >
                    {providerName[provider]}と連携
                  </button>
                {/if}
              </div>
            {/each}
            {#if !$me.hasPassword && linked.length === 1}<small>
                解除するには他のログイン方法を追加してください。
              </small>{/if}
          </section>
        {/if}
        {#if $me.hasPassword || $authConfig.mail}
          <form
            class="stack"
            onsubmit={(event) => {
              event.preventDefault()
              auth('change')
            }}
          >
            <h2>メールアドレスとパスワード</h2>
            <label class="field">
              メールアドレス<input
                type="email"
                required
                readonly={!$authConfig.emailRegistration || (!$authConfig.mail && $me.emailVerified)}
                bind:value={email}
                autocomplete="email"
              />
            </label>
            {#if $authConfig.mail && (email !== $me.email || !$me.emailVerified)}
              {@render verification()}
            {:else if $me.emailVerified && email === $me.email}<small>確認済みです。</small>{/if}
            <label class="field">
              新しいパスワード<input
                required={!$me.hasPassword}
                type="password"
                minlength="10"
                autocomplete="new-password"
                bind:value={newPassword}
                placeholder={$me.hasPassword ? '変更する場合のみ10文字以上' : '10文字以上'}
              />
            </label>
            <small class="muted">変更すると他の端末からログアウトします。</small>
            <div><button class="primary" disabled={saving || needsProof}>変更を保存</button></div>
          </form>
        {/if}
        <details>
          <summary class="error">退会する</summary>
          <div class="panel stack">
            <p>退会は取り消せません。対局記録や発見者名は「退会したユーザー」として残ります。</p>
            <label class="check">
              <input type="checkbox" bind:checked={terms} />退会してアカウントを削除します
            </label>
            {#if !$me.hasPassword}
              <p>連携済みのアカウントで認証すると、退会が確定します。</p>
              {#each linked as provider}
                <button
                  class="danger"
                  disabled={!terms || saving}
                  onclick={() => external(provider, 'delete')}
                >
                  {providerName[provider]}で認証して退会
                </button>
              {/each}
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
