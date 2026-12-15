<script lang="ts">
  import { route, me, go, toast } from './app'
  import { query, mutate } from './query'
  import { create, join, roomName, type Lobby } from './play/api'
  import Avatar from './Avatar.svelte'
  import { Plus } from 'lucide-svelte'

  let name = '',
    description = '',
    filter = ''
  let editing = false
  let busy = false
  const clubs = query<any[]>('clubs.list')
  const lobby = query<Lobby>('play.lobby')
  $: key = $route[1] || ''
  $: detail = query('clubs.get', { id: key })
  $: club = $detail.data
  $: mine = club?.owner.id === $me.id
  $: rooms = $lobby.data?.rooms.filter((r) => r.club === key) || []
  $: resetForm(key)
  function resetForm(_key: string) {
    editing = false
    name = description = ''
  }
  function edit() {
    name = club?.name || ''
    description = club?.description || ''
    editing = true
  }
  async function submit() {
    if (busy) return
    busy = true
    const response = await mutate('clubs.save', { id: key, name, description })
    busy = false
    if (response) {
      editing = false
      go('/clubs/' + (response.id || key))
    }
  }
  async function room(fn: () => Promise<void>) {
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
  async function leave() {
    if (
      !confirm(
        club.members.length === 1
          ? '最後のメンバーです。脱退してクラブを閉じますか？'
          : 'クラブを脱退しますか？',
      )
    )
      return
    if (await mutate('clubs.leave', { id: key })) go('/clubs')
  }
</script>

<div class="page">
  <div class="spread">
    <h1>クラブ</h1>
    {#if key}<a href="#/clubs">一覧へ戻る</a>
    {:else if !$me.guest}<button class="primary" on:click={edit}>
        <Plus size={20} />クラブを作る
      </button>
    {:else}<a href="#/user/login">ログインして参加</a>{/if}
  </div>
  {#if editing}
    <form class="panel stack" on:submit|preventDefault={submit}>
      <label class="field">クラブ名<input bind:value={name} required maxlength="32" /></label>
      <label class="field">
        説明<textarea bind:value={description} maxlength="600" rows="4"></textarea>
      </label>
      <div class="row">
        <button class="primary" disabled={busy}>{key ? '保存' : '作成'}</button>
        <button type="button" on:click={() => (editing = false)}>キャンセル</button>
      </div>
    </form>
  {:else if !key}
    <input
      type="search"
      bind:value={filter}
      placeholder="クラブ名で探す"
      aria-label="クラブ名で探す"
    />
    {#each $clubs.data?.filter((c) => c.name.includes(filter)) || [] as c}
      <div class="spread panel">
        <div class="stack">
          <h2><a href={'#/clubs/' + c.id}>{c.name}</a></h2>
          <p>{c.description}</p>
          <small class="muted">管理者　{c.owner.name}　・　{c.size}人</small>
        </div>
        {#if c.joined}<span class="tag accent">所属中</span>
        {:else if !$me.guest}<button
            on:click={() => mutate('clubs.join', { id: c.id }, '参加しました。')}
          >
            参加
          </button>{/if}
      </div>
    {:else}<p class="empty">該当するクラブはありません。</p>{/each}
  {:else if club}
    <section class="panel stack">
      <div class="spread">
        <h2>{club.name}</h2>
        <div class="row">
          {#if mine}<button on:click={edit}>編集</button>{/if}
          {#if club.joined}<button on:click={leave}>脱退</button>
          {:else if !$me.guest}<button
              class="primary"
              on:click={() => mutate('clubs.join', { id: key })}
            >
              参加
            </button>{/if}
        </div>
      </div>
      <p>{club.description}</p>
      <small>管理者　{club.owner.name}</small>
    </section>
    {#if club.joined}
      <div class="spread">
        <h2>クラブ限定の部屋</h2>
        <button class="primary" disabled={busy} on:click={() => room(() => create({ club: key }))}>
          <Plus size={20} />部屋を作る
        </button>
      </div>
      {#each rooms as r}
        <div class="spread">
          <b>{roomName(r)}　{r.seats}人</b>
          {#if r.joined}<a href={'#/room/' + r.id}>戻る</a>
          {:else if r.phase === 'playing'}<a href={'#/watch/' + r.id}>観戦</a>
          {:else}<button disabled={busy} on:click={() => room(() => join(r.id))}>参加</button>{/if}
        </div>
      {:else}<p class="muted">現在、部屋はありません。</p>{/each}
    {/if}
    <h2>メンバー　{club.members.length}人</h2>
    <div class="scroll">
      <table>
        <thead>
          <tr>
            <th>順位</th><th>名前</th><th>レート（標準・2人）</th>{#if mine}<th>管理</th>{/if}
          </tr>
        </thead>
        <tbody>
          {#each club.members as p, i}
            <tr>
              <td>{i + 1}</td><td>
                <a class="row" href={'#/user/' + p.handle}><Avatar user={p} size={28} />{p.name}</a>
              </td><td>{p.rating}</td>
              {#if mine}<td>
                  {#if p.id !== $me.id}<button
                      on:click={() =>
                        confirm(p.name + 'さんに管理権限を渡しますか？') &&
                        mutate('clubs.transfer', { id: key, uid: p.id })}
                    >
                      譲る
                    </button>{/if}
                </td>{/if}
            </tr>
          {/each}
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
