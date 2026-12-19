<script lang="ts">
  import { features } from './features'
  import {
    me,
    account,
    startTraq,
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
  import { ratingGroups, type Sheet } from './stats/model'
  import Avatar from './Avatar.svelte'
  import { iconTypes, prepareIcon } from './icon'
  import UserHeader from './UserHeader.svelte'
  import { create } from './play/api'
  import { presets, type Preset } from './rules/types'
  import { Search } from 'lucide-svelte'

  let email = '',
    password = '',
    newPassword = '',
    deletePassword = '',
    handle = '',
    name = '',
    favorite = '',
    bio = '',
    icon = ''
  let iconFile: HTMLInputElement
  let pendingIcon: Awaited<ReturnType<typeof prepareIcon>> | null | undefined
  let readingIcon = false
  $: iconUrl = pendingIcon === undefined ? $me.iconUrl : pendingIcon?.preview
  let error = ''
  let saving = false
  let initialized = ''
  let terms = false
  let filter = 'all'
  let search = ''
  let q = ''
  let reporting = false
  let reason = ''
  let privacy: Record<string, string> = {
    profile: 'public',
    book: 'public',
    history: 'public',
    online: 'friends',
  }
  const scopes = [
    ['profile', 'プロフィール'],
    ['book', '図鑑'],
    ['history', '対局履歴'],
    ['online', 'オンライン状態'],
  ].filter(([key]) => key !== 'book' || features.stats)
  const pages = ['login', 'register', 'edit', 'privacy', 'settings', 'search', 'friends', 'admin']
  $: section = $route[1] || ''
  $: registering = section === 'register'
  $: emailLogin = section === 'login' && $route[2] === 'email'
  $: publicHandle = pages.includes(section) ? '' : section
  $: mine = !publicHandle || publicHandle === $me.handle
  $: pageKey = $me.id + '/' + $route.join('/')
  $: if ($ready && initialized !== pageKey) {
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
    reporting = terms = false
    privacy = {
      profile: 'public',
      book: 'public',
      history: 'public',
      online: 'friends',
      ...$me.privacy,
    }
  }
  $: browsing = !pages.includes(section) || ['login', 'register'].includes(section)
  $: person = query('users.profile', { handle: publicHandle }, browsing)
  $: contacts = query<any[]>('users.search', { filter, q }, section === 'search')
  $: reports = query<any[]>('reports.list', {}, section === 'admin' && $me.admin)
  $: current = $person.data
  $: profile = current?.profile
  $: history = query<Sheet[]>(
    'stats.history',
    { handle: publicHandle },
    features.stats && !!profile?.ratedGames,
  )
  async function copyText(value: string, message: string) {
    try {
      await navigator.clipboard.writeText(value)
      toast(message)
    } catch {
      toast('コピーできませんでした。ブラウザの権限を確認してください。', true)
    }
  }

  async function auth(action: string) {
    if (saving) return
    error = ''
    saving = true
    try {
      if (action === 'traq' || action === 'traqDelete') {
        await startTraq(action === 'traq' ? 'login' : 'delete')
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
      location.replace(
        location.pathname +
          location.search +
          (action === 'delete' || action === 'logout' ? '#/' : '#/user'),
      )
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
  async function report() {
    if (await mutate('reports.add', { id: current.id, reason }, '通報を受け付けました。')) {
      reporting = false
      reason = ''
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
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    {#if !emailLogin && !registering}
      <div class="stack methods">
        {#if $traqEnabled}
          <button disabled={saving} on:click={() => auth('traq')}>
            <img src="/traq-logo.svg" alt="" width="24" height="22" />traQでログイン
          </button>
        {/if}
        <button disabled={saving} on:click={() => go('/user/login/email')}>
          メールアドレスでログイン
        </button>
        <button disabled={saving} on:click={() => go('/user/register')}>
          メールアドレスで新規登録
        </button>
      </div>
    {:else}
      <form class="stack" on:submit|preventDefault={() => auth(section)}>
        {#if registering}
          <small>
            今日のゲスト対局{#if features.stats}と図鑑{/if}の記録を引き継ぎます。
          </small>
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
    {#if section === 'edit'}
      <form class="form stack" on:submit|preventDefault={edit}>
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
                on:change={(event) => chooseIcon(event.currentTarget)}
              />
              <button
                type="button"
                disabled={saving || readingIcon}
                on:click={() => iconFile.click()}
                aria-describedby="icon-help"
              >
                {readingIcon ? '読み込み中…' : iconUrl ? '画像を変更' : '画像を選ぶ'}
              </button>
              {#if iconUrl}
                <button
                  type="button"
                  disabled={saving || readingIcon}
                  on:click={() => {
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
      <form class="form stack" on:submit|preventDefault={edit}>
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
          <button on:click={() => auth('logout')} disabled={saving}>ログアウト</button>
        </div>
        <details>
          <summary>アカウントの内部ID</summary>
          <div class="row">
            <code>{$me.id}</code>
            <button on:click={() => copyText($me.id, '内部IDをコピーしました。')}>コピー</button>
          </div>
        </details>
        {#if $me.traq}
          <p>traQでログインしています。</p>
        {:else}
          <form class="stack" on:submit|preventDefault={() => auth('change')}>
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
              <button
                class="danger"
                disabled={!terms || saving}
                on:click={() => auth('traqDelete')}
              >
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
                on:click={() => auth('delete')}
              >
                退会を確定
              </button>
            {/if}
          </div>
        </details>
      </section>
    {:else if section === 'search'}
      <form class="row" on:submit|preventDefault={() => (q = search)}>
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
            <button class:active={filter === value} on:click={() => (filter = value)}>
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
            {#if p.friend}<button on:click={() => invite(p.id)}>通信対局</button>{/if}
            {#if !$me.guest}<button on:click={() => follow(p)}>
                {p.following ? 'フォロー解除' : 'フォロー'}
              </button>{/if}
          </div>
        </div>
      {:else}<p class="empty">該当するユーザーはいません。</p>{/each}
    {:else if section === 'admin' && $me.admin}
      {#each $reports.data || [] as r}
        <div class="panel stack">
          <b>{r.user.name} ・ {r.report.closed ? '確認済み' : '未確認'}</b>
          <p>{r.report.reason}</p>
          <div class="row">
            {#if r.report.room}<a href={'#/replay/' + r.report.room}>対象局</a>{/if}
            <button on:click={() => mutate('reports.resolve', { id: r.report.id })}>
              確認済みにする
            </button>
            <button
              class="danger"
              on:click={() =>
                confirm('アカウントの利用状態を変更しますか？') &&
                mutate('reports.resolve', { id: r.report.id, suspend: !r.suspended })}
            >
              {r.suspended ? '停止を解除' : '利用停止'}
            </button>
          </div>
        </div>
      {:else}<p>通報はありません。</p>{/each}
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
            on:click={() =>
              copyText(
                location.origin + location.pathname + '#/user/' + current.handle,
                'プロフィールのリンクをコピーしました。',
              )}
          >
            リンクをコピー
          </button>
        {:else if !$me.guest}
          <div class="row">
            {#if current.friend}<button on:click={() => invite(current.id)}>通信対局</button>{/if}
            <button class:primary={!current.following} on:click={() => follow(current)}>
              {current.following ? 'フォロー解除' : 'フォロー'}
            </button>
            <button on:click={() => (reporting = !reporting)}>通報</button>
          </div>
        {/if}
      </div>
      {#if reporting}
        <form class="panel stack" on:submit|preventDefault={report}>
          <label class="field">
            通報理由<textarea rows="3" required maxlength="500" bind:value={reason}></textarea>
          </label>
          <div><button class="danger">通報する</button></div>
        </form>
      {/if}
      {#if profile}
        {#if current.bio}<p class="bio">{current.bio}</p>{/if}
        {#if current.favorite}<div class="row">
            推し素数 <button class="link number" on:click={() => numberInfo(current.favorite)}>
              {current.favorite}
            </button>
          </div>{/if}
        {#if features.stats}<div class="metrics panel">
            {#each [['段級位', profile.rank], ['標準・2人戦', profile.standard], ['出会った素数', profile.count + '種類'], ['新種発見', profile.discoveries + '種類'], ['対局数', profile.games + '局'], ['勝利', profile.wins + '局']] as [label, n]}
              <div>
                <small class="muted">{label}</small>
                <h2 class="num">{n}</h2>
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
            {#if $history.data?.length}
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
          </div>{/if}
      {:else}<p class="muted">プロフィールは非公開です。</p>{/if}
      <div class="row">
        {#if features.stats && current.book}<a
            class="button"
            href={'#/stats/book/' + current.handle}
          >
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
