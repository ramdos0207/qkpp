<script lang="ts">
  import { me } from '../app'
  import type { EventDetail, Change } from './model'
  interface Props {
    event: EventDetail
    host: boolean
    saving: boolean
    change: Change
    names: Map<string, string>
  }

  let { event, host, saving, change, names }: Props = $props()
  const entries = $derived(new Map(event.entrants.map((p) => [p.user.id, p])))
  const registration = $derived(event.status === 'open')
  const check = $derived(registration && host && event.onsite)
  const teams = $derived(event.teams.filter((t) => !event.round || t.ready))
</script>

<section class="stack">
  {#if !event.round}<h2>登録クラブ</h2>{/if}
  {#if teams.length}
    <div class="rosters">
      {#each teams as team (team.id)}
        {@const complete = team.members.every((p) => entries.get(p)?.eligible)}
        <article class="stack">
          <div class="spread">
            <h3><a href={'#/clubs/' + team.id}>{team.name}</a></h3>
            {#if registration}
              <strong class:accent={team.ready} class:warning={!complete}>
                {!complete
                  ? '選手の確認が必要'
                  : team.ready
                    ? '全員受付済み'
                    : team.members.filter((p) => entries.get(p)?.checked).length +
                      ' / ' +
                      event.teamSize +
                      '人受付'}
              </strong>
            {/if}
          </div>
          {#each team.members as user, i}
            {@const entry = entries.get(user)}
            <div class="spread">
              <div class="member">
                <small class="muted">{event.roles[i]}</small>
                {#if entry?.user.handle}
                  <a class:mine={user === $me.id} href={'#/user/' + entry.user.handle}>
                    {names.get(user)}
                  </a>
                {:else}<span>{entry?.user.name || '未登録'}</span>{/if}
              </div>
              {#if registration && entry}
                <div class="row">
                  <small class:accent={entry.checked} class:warning={!entry.eligible}>
                    {!entry.eligible ? '参加条件外' : entry.checked ? '受付済み' : '未受付'}
                  </small>
                  {#if check && entry.eligible}
                    <button
                      disabled={saving}
                      onclick={() => change('check', { uid: user, checked: !entry.checked })}
                    >
                      {entry.checked ? '取消' : '受付'}
                    </button>
                  {/if}
                </div>
              {/if}
            </div>
          {/each}
          {#if check && complete}
            <div>
              <button
                disabled={saving}
                onclick={() => change('check', { club: team.id, checked: !team.ready })}
              >
                {team.ready ? '全員の受付を取り消す' : '全員を受付'}
              </button>
            </div>
          {/if}
        </article>
      {/each}
    </div>
  {:else}
    <p class="muted">登録されたクラブはまだありません。</p>
  {/if}
</section>

<style>
  .rosters {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(368px, 100%), 1fr));
    gap: 24px 32px;
  }
  article {
    gap: 8px;
  }
  article > .spread {
    border-bottom: 2px solid var(--line);
    padding-bottom: 8px;
  }
  article strong {
    font-size: var(--sm);
  }
  .member {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    align-items: center;
    gap: 12px;
  }
  .member a {
    color: var(--text);
  }
  .member a.mine {
    font-weight: 700;
    color: var(--accent);
  }
</style>
