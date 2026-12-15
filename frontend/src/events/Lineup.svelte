<script lang="ts">
  import { ArrowUp, ArrowDown } from 'lucide-svelte'
  import type { Identity } from '../app'
  import { query } from '../query'
  import { labels, type EventDetail, type Team, type Change } from './model'
  export let club: string
  export let existing: Team | undefined
  export let event: EventDetail
  export let saving: boolean
  export let change: Change

  const details = query<{ members: Identity[] }>('clubs.get', { id: club })
  let expanded = !existing || existing.members.includes('')
  let members = [...(existing?.members || event.roles.map(() => ''))]
  $: registered = new Set(event.teams.filter((t) => t.id !== club).flatMap((t) => t.members))
  $: available = $details.data?.members.filter((p) => !registered.has(p.id)) || []
  $: valid =
    members.every((id) => available.some((p) => p.id === id)) &&
    members.length === new Set(members).size
  $: changed = !existing || members.some((p, i) => p !== existing?.members[i])
  $: names = labels(available)

  function swap(i: number, j: number) {
    const first = members[i]
    members[i] = members[j]
    members[j] = first
  }
  function save() {
    if (!valid || !changed || saving) return
    if (
      existing &&
      !confirm('出場順を更新しますか？ 役割を変更した選手は再度チェックインが必要です。')
    )
      return
    void change('lineup', { club, members, version: existing?.version }, '出場順を登録しました。')
  }
  function remove() {
    if (
      existing &&
      confirm(existing.name + 'の参加を取り消しますか？ 全員の受付も取り消します。')
    ) {
      void change(
        'lineup',
        { club, members: [], version: existing.version },
        '参加を取り消しました。',
      )
    }
  }
</script>

{#if $details.error}
  <p class="error" role="alert">{$details.error}</p>
{:else if $details.data}
  <details bind:open={expanded}>
    <summary>{existing ? '選手を変更する' : '出場選手を選ぶ'}</summary>
    <form class="stack" on:submit|preventDefault={save}>
      <small class="muted">
        1人につき1つのクラブ、1つの役割で出場できます。登録すると選手に通知します。
      </small>
      {#if available.length < event.teamSize}
        <p class="warning">
          出場できる選手は{available.length}人です。<a href={'#/clubs/' + club}>
            クラブのメンバー
          </a>と他のクラブでの登録を確認してください。
        </p>
      {/if}
      {#each event.roles as role, i}
        <div class="order">
          <label>
            <strong>{role}</strong>
            <select required bind:value={members[i]}>
              <option value="">選手を選択</option>
              {#each available as player (player.id)}
                <option
                  value={player.id}
                  disabled={members.includes(player.id) && members[i] !== player.id}
                >
                  {names.get(player.id)}
                </option>
              {/each}
            </select>
          </label>
          <button
            type="button"
            class="icon"
            aria-label={role + 'を上へ'}
            disabled={!i || saving}
            on:click={() => swap(i, i - 1)}
          >
            <ArrowUp size={16} />
          </button>
          <button
            type="button"
            class="icon"
            aria-label={role + 'を下へ'}
            disabled={i === members.length - 1 || saving}
            on:click={() => swap(i, i + 1)}
          >
            <ArrowDown size={16} />
          </button>
        </div>
      {/each}
      <div class="row">
        <button class="primary" disabled={saving || !valid || !changed}>
          {existing ? '出場順を更新' : '出場順を登録'}
        </button>
        {#if existing}<button type="button" class="danger" disabled={saving} on:click={remove}>
            クラブの参加を取り消す
          </button>{/if}
      </div>
    </form>
  </details>
{/if}

<style>
  details {
    max-width: 640px;
  }
  form {
    padding-top: 16px;
  }
  .order {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 44px 44px;
    gap: 8px;
    align-items: center;
  }
  label {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    align-items: center;
    gap: 12px;
  }
  label strong {
    font-size: var(--sm);
  }
  select {
    width: 100%;
  }
</style>
