<script lang="ts">
  import type { Identity } from '../app'
  import { query } from '../query'
  import type { EventDetail, Change } from './model'

  let { event, change, saving }: { event: EventDetail; change: Change; saving: boolean } = $props()
  let search = $state('')
  const q = $derived(search.trim().replace(/^@/, ''))
  const results = $derived(query<Identity[]>('users.search', { q }, !!q, 250))
  function grant(user: Identity, grant: boolean) {
    if (
      !confirm(
        user.name +
          '（@' +
          user.handle +
          '）を共同主催者' +
          (grant ? 'に追加' : 'から解除') +
          'しますか？',
      )
    )
      return
    void change('host', { uid: user.id, grant })
    search = ''
  }
</script>

<details>
  <summary>共同主催者を管理</summary>
  <div class="stack">
    <small class="muted">
      共同主催者は大会の設定、進行、中止、ほかの共同主催者の追加・解除ができます。作成者は解除できません。
    </small>
    {#each event.hosts as user}
      <div class="spread">
        <span>{user.name}（@{user.handle}）</span>
        <button disabled={saving} onclick={() => grant(user, false)}>解除</button>
      </div>
    {/each}
    <label class="field">
      共同主催者を検索<input type="search" placeholder="表示名・ユーザーID" bind:value={search} />
    </label>
    {#if q}
      {#if $results.error}<p role="alert" class="error">{$results.error}</p>
      {:else if $results.data}
        {#each $results.data.filter((u) => u.id !== event.owner.id && !event.hosts.some((h) => h.id === u.id)) as user}
          <div class="spread">
            <span>{user.name}（@{user.handle}）</span>
            <button disabled={saving} onclick={() => grant(user, true)}>共同主催者に追加</button>
          </div>
        {:else}<small class="muted">追加できるユーザーが見つかりません。</small>{/each}
      {/if}
    {/if}
  </div>
</details>
