<script lang="ts">
  import Pager from './Pager.svelte'
  import { route, me, go, toast, type Identity } from './app'
  import { query, mutate } from './query'
  import { create, enterRoom, roomEntry, roomName, type Lobby } from './play/api'
  import Avatar from './Avatar.svelte'
  import UserHeader from './UserHeader.svelte'
  import Share from './play/Share.svelte'
  import { Plus } from '@lucide/svelte'

  const modes = { open: '自由参加', request: '承認制', closed: '募集停止' }
  type Mode = keyof typeof modes
  type Club = {
    id: string
    name: string
    description: string
    owner: Identity
    admission: Mode
    requested: boolean
    size: number
    joined: boolean
  }
  type Detail = Club & {
    members: (Identity & { rating: number })[]
    pending?: Identity[]
  }

  let name = $state(''),
    description = $state(''),
    filter = $state(''),
    search = $state('')
  let admission: Mode = $state('open')
  let mineOnly = $state(false)
  let editing = $state(false)
  let busy = $state(false)
  function resetForm(_key: string) {
    editing = false
    name = description = search = ''
    admission = 'open'
  }
  function edit() {
    name = club?.name || ''
    description = club?.description || ''
    admission = club?.admission || 'open'
    editing = true
  }
  async function run(fn: () => Promise<unknown>) {
    if (busy) return
    busy = true
    try {
      await fn()
    } catch (e) {
      toast((e as Error).message, true)
    } finally {
      busy = false
    }
  }
  async function submit() {
    const response = await mutate('clubs.save', { id: key, name, description, admission })
    if (response) {
      editing = false
      go('/clubs/' + (response.id || key))
    }
  }
  async function decide(uid: string, approve: boolean) {
    await mutate(
      'clubs.decide',
      { id: key, uid, approve },
      approve ? '参加を承認しました。' : '参加申請を見送りました。',
    )
  }
  async function apply(c: Club) {
    if (c.requested && c.admission !== 'open') {
      await mutate('clubs.leave', { id: c.id }, '申請を取り消しました。')
    } else {
      const result = await mutate('clubs.join', { id: c.id })
      if (result) toast(c.admission === 'request' ? '参加を申請しました。' : '参加しました。')
    }
  }
  const action = (c: Club) =>
    c.admission === 'open' ? '参加' : c.requested ? '申請を取り消す' : '参加を申請'
  async function leave() {
    if (
      !club ||
      !confirm(
        club.members.length === 1
          ? '最後のメンバーです。脱退してクラブを閉じますか？'
          : 'クラブを脱退しますか？',
      )
    )
      return
    if (await mutate('clubs.leave', { id: key })) go('/clubs')
  }
  const pageSize = 30
  let page = $state(0)
  function resetPage(..._inputs: unknown[]) {
    page = 0
  }
  const key = $derived($route[1] || '')
  const clubs = $derived(query<Club[]>('clubs.list', {}, !key))
  const detail = $derived(query<Detail>('clubs.get', { id: key }, !!key))
  const club = $derived($detail.data)
  const mine = $derived(club?.owner.id === $me.id)
  const lobby = $derived(query<Lobby>('play.lobby', {}, !!club?.joined))
  const rooms = $derived($lobby.data?.rooms.filter((r) => r.club === key) || [])
  const members = $derived(
    (club?.members || [])
      .map((p, index) => ({ ...p, rank: index + 1 }))
      .filter(
        (p) =>
          !club ||
          club.members.length <= 8 ||
          (p.name + ' ' + p.handle).toLowerCase().includes(search.toLowerCase()),
      ),
  )
  $effect(() => {
    resetForm(key)
  })
  const filtered = $derived(
    ($clubs.data || []).filter((c) => (!mineOnly || c.joined) && c.name.includes(filter)),
  )
  $effect(() => {
    resetPage(filter, mineOnly, key)
  })
  const shown = $derived(filtered.slice(page * pageSize, (page + 1) * pageSize))
</script>

<div class="page">
  {#if $me.guest}
    <div class="spread">
      <h1>クラブ</h1>
      {#if key}<a href="#/clubs">一覧へ戻る</a>
      {:else}<a href="#/user/login">ログインして参加</a>{/if}
    </div>
  {:else}
    <UserHeader active="clubs" />
    <div class="row">
      {#if key}<a href="#/clubs">一覧へ戻る</a>
      {:else}<button class="primary" onclick={edit}>
          <Plus size={20} />クラブを作る
        </button>{/if}
    </div>
  {/if}
  {#if editing}
    <form
      class="panel stack"
      onsubmit={(event) => {
        event.preventDefault()
        run(submit)
      }}
    >
      <label class="field">クラブ名<input bind:value={name} required maxlength="32" /></label>
      <label class="field">
        説明<textarea bind:value={description} maxlength="600" rows="4"></textarea>
      </label>
      <label class="field">
        参加方法
        <select bind:value={admission}>
          {#each Object.entries(modes) as [id, label]}<option value={id}>{label}</option>{/each}
        </select>
      </label>
      <small class="muted">
        クラブの説明と名簿は公開されます。参加申請は管理者だけが確認できます。
      </small>
      <div class="row">
        <button class="primary" disabled={busy}>{key ? '保存' : '作成'}</button>
        <button type="button" onclick={() => (editing = false)}>キャンセル</button>
      </div>
    </form>
  {:else if !key}
    <div class="row">
      <input
        type="search"
        bind:value={filter}
        placeholder="クラブ名で探す"
        aria-label="クラブ名で探す"
      />
      {#if !$me.guest}<label class="check">
          <input type="checkbox" bind:checked={mineOnly} />所属中のみ
        </label>{/if}
    </div>
    {#if $clubs.error}<p role="alert" class="error">{$clubs.error}</p>
    {:else if $clubs.data}
      <Pager label="クラブのページ送り" total={filtered.length} size={pageSize} bind:page />
      {#each shown as c (c.id)}
        <div class="spread panel">
          <div class="stack">
            <h2><a href={'#/clubs/' + c.id}>{c.name}</a></h2>
            <p>{c.description}</p>
            <small class="muted">
              管理者　{c.owner.name}　・　{c.size}人　・　{modes[c.admission]}
            </small>
          </div>
          {#if c.joined}<span class="tag accent">所属中</span>
          {:else if !$me.guest && (c.admission !== 'closed' || c.requested)}
            <div class="row">
              {#if c.requested}<span class="tag">申請中</span>{/if}
              <button disabled={busy} onclick={() => run(() => apply(c))}>{action(c)}</button>
            </div>
          {/if}
        </div>
      {:else}<p class="empty">該当するクラブはありません。</p>{/each}
    {/if}
  {:else if club}
    {@const current = club}
    <section class="panel stack">
      <div class="spread">
        <h2>{club.name}</h2>
        <div class="row">
          {#if mine}<button onclick={edit}>編集</button>{/if}
          {#if club.joined}<button disabled={busy} onclick={() => run(leave)}>脱退</button>
          {:else if !$me.guest && (club.admission !== 'closed' || club.requested)}
            {#if club.requested}<span class="tag">申請中</span>{/if}
            <button
              class:primary={!club.requested}
              disabled={busy}
              onclick={() => run(() => apply(current))}
            >
              {action(club)}
            </button>
          {/if}
        </div>
      </div>
      <p>{club.description}</p>
      <div class="spread">
        <small>管理者　{club.owner.name}　・　{modes[club.admission]}</small>
        <Share path={'/clubs/' + club.id} label="クラブリンク" share />
      </div>
    </section>
    {#if mine && club.pending?.length}
      <section class="stack" aria-label="参加申請">
        <h2>参加申請　{club.pending.length}件</h2>
        {#each club.pending as p}
          <div class="spread">
            <a href={'#/user/' + p.handle}>{p.name}　@{p.handle}</a>
            <div class="row">
              <button onclick={() => run(() => decide(p.id, true))} disabled={busy}>承認</button>
              <button onclick={() => run(() => decide(p.id, false))} disabled={busy}>
                見送る
              </button>
            </div>
          </div>
        {/each}
      </section>
    {/if}
    {#if club.joined}
      <div class="spread">
        <h2>クラブ限定の部屋</h2>
        <button class="primary" disabled={busy} onclick={() => run(() => create({ club: key }))}>
          <Plus size={20} />部屋を作る
        </button>
      </div>
      {#each rooms as r}
        <div class="spread">
          <b>{roomName(r)}　{r.seats}人</b>
          <button disabled={busy} onclick={() => run(() => enterRoom(r))}>
            {roomEntry(r).label}
          </button>
        </div>
      {:else}<p class="muted">現在、部屋はありません。</p>{/each}
    {/if}
    <div class="spread">
      <h2>メンバー　{club.members.length}人</h2>
      {#if club.members.length > 8}<input
          type="search"
          placeholder="名前やIDで絞り込み"
          aria-label="メンバーを絞り込み"
          bind:value={search}
        />{/if}
    </div>
    <div class="scroll">
      <table>
        <thead>
          <tr>
            <th>順位</th><th>名前</th><th>レート（標準・2人）</th>{#if mine}<th>管理</th>{/if}
          </tr>
        </thead>
        <tbody>
          {#each members as p}
            <tr>
              <td>{p.rank}</td><td>
                <a class="row" href={'#/user/' + p.handle}><Avatar user={p} size={28} />{p.name}</a>
              </td><td>{p.rating}</td>
              {#if mine}<td>
                  {#if p.id !== $me.id}<button
                      disabled={busy}
                      onclick={() =>
                        confirm(p.name + 'さんに管理権限を渡しますか？') &&
                        run(() => mutate('clubs.transfer', { id: key, uid: p.id }))}
                    >
                      譲る
                    </button>{/if}
                </td>{/if}
            </tr>
          {:else}<tr><td colspan={mine ? 4 : 3}>該当するメンバーはいません。</td></tr>{/each}
        </tbody>
      </table>
    </div>
  {:else if $detail.error}<p class="error">{$detail.error}</p>{/if}
</div>

<style>
  p {
    white-space: pre-wrap;
  }
  input[type='search'] {
    max-width: 440px;
  }
</style>
