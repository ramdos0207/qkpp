<script lang="ts">
  import Pager from './Pager.svelte'
  import { me, route } from './app'
  import { readable } from 'svelte/store'
  import { query, type Result } from './query'
  import { status, type EventInfo } from './events/model'
  import Create from './events/Create.svelte'
  import Detail from './events/Detail.svelte'
  import Overview from './events/Overview.svelte'
  import { Plus } from '@lucide/svelte'

  let filter = $state('')
  let kind = $state('')
  let term = $state('')
  let mine = $state(false)
  const pageSize = 30
  let page = $state(0)
  function resetPage(..._inputs: unknown[]) {
    page = 0
  }
  const slug = $derived($route[1] || '')
  const list = $derived(
    slug ? readable<Result<EventInfo[]>>({}) : query<EventInfo[]>('events.list'),
  )
  const filtered = $derived(
    ($list.data || []).filter(
      (e) =>
        (!filter || e.status === filter) &&
        (!kind || (kind === 'team' ? e.teamSize > 1 : e.teamSize === 1)) &&
        (!mine || e.host || e.joined) &&
        [e.name, e.owner.name, e.venue, ...e.hosts.map((h) => h.name)].some((v) =>
          v.toLowerCase().includes(term.trim().toLowerCase()),
        ),
    ),
  )
  $effect(() => {
    resetPage(term, filter, mine, kind)
  })
  const shown = $derived(filtered.slice(page * pageSize, (page + 1) * pageSize))
</script>

<div class="page">
  <div class="spread">
    <h1>{slug === 'new' ? '大会を作る' : '大会'}</h1>
    {#if slug}
      <a href="#/events">大会一覧へ</a>
    {:else if !$me.guest}
      <a class="button primary" href="#/events/new"><Plus size={20} />大会を作る</a>
    {:else}<a href="#/user/login">ログインして参加</a>{/if}
  </div>
  {#if slug === 'new'}
    {#if $me.guest}<a href="#/user/register">登録して大会を作る</a>
    {:else}<Create />{/if}
  {:else if slug}
    {#key slug}<Detail id={slug} />{/key}
  {:else}
    <div class="row filters">
      <input
        type="search"
        placeholder="大会名・主催者・会場"
        aria-label="大会を検索"
        bind:value={term}
      />
      <select bind:value={filter} aria-label="大会の状態">
        <option value="">すべての大会</option>
        {#each Object.entries(status) as [key, value]}<option value={key}>{value}</option>{/each}
      </select>
      <select bind:value={kind} aria-label="参加単位">
        <option value="">個人戦・団体戦</option>
        <option value="individual">個人戦</option><option value="team">クラブ団体戦</option>
      </select>
      {#if !$me.guest}<label class="check">
          <input type="checkbox" bind:checked={mine} />参加・主催した大会
        </label>{/if}
    </div>
    {#if $list.error}<p class="error" role="alert">{$list.error}</p>
    {:else if !$list.data}<p class="muted">大会を読み込んでいます。</p>
    {:else}
      <Pager label="大会のページ送り" total={filtered.length} size={pageSize} bind:page />
      {#each shown as e (e.id)}
        <div class="event spread">
          <Overview event={e} />
          <div class="row">
            {#if e.joined}<span class="tag">{e.ready ? '受付済み' : '登録済み'}</span>{/if}
            <small class="muted">
              {e.teamSize > 1 ? e.teamCount + 'クラブ ・ ' : ''}{e.entries}人
            </small>
            <a href={'#/events/' + e.id} class="button">{e.status === 'ended' ? '結果' : '詳細'}</a>
          </div>
        </div>
      {:else}
        <p class="empty panel">該当する大会はありません。</p>
      {/each}
    {/if}
  {/if}
</div>

<style>
  .event {
    border-bottom: 2px solid var(--line);
    padding-bottom: 24px;
  }
  .filters input {
    flex: 1 1 240px;
  }
  .filters select {
    width: auto;
    flex: 0 1 auto;
  }
  @media (max-width: 767px) {
    .filters select {
      flex: 1 1 144px;
    }
  }
</style>
