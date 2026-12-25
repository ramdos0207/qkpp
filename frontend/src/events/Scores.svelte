<script lang="ts">
  import { Download } from '@lucide/svelte'
  import { toast } from '../app'
  import { certificate } from '../certificate'
  import type { EventDetail } from './model'
  interface Props {
    event: EventDetail
    names: Map<string, string>
  }

  let { event, names }: Props = $props()
  const team = $derived(event.teamSize > 1)
  const clubs = $derived(new Map(event.teams.map((t) => [t.id, t])))
  const assignments = $derived(
    new Map(
      event.teams.flatMap((t) =>
        t.members.map((p, i) => [p, { club: t.name, role: event.roles[i] }] as const),
      ),
    ),
  )
  const ended = $derived(event.status === 'ended')
  let busy = $state(false)
  async function download(i: number, recipient: string, caption: string) {
    if (!ended || busy || i >= 3) return
    busy = true
    try {
      await certificate(
        '賞状',
        recipient,
        ['優勝', '準優勝', '第3位'][i],
        caption,
        new Date(event.start).toLocaleDateString('ja-JP', { dateStyle: 'long' }),
      )
    } catch (e) {
      toast((e as Error).message, true)
    } finally {
      busy = false
    }
  }
</script>

<section class="stack">
  {#if team}
    <div class="scroll">
      <table>
        <thead>
          <tr>
            <th>順位</th><th>クラブ</th><th class="desktop">勝</th><th class="desktop">敗</th>
            <th class="desktop">個人の合計勝数</th><th class="desktop">個人の合計敗数</th>
            <th class="desktop">相手の勝数</th>{#if ended}<th> 賞状 </th>{/if}
          </tr>
        </thead>
        <tbody>
          {#each event.teamStandings as row, i (row.club)}
            {@const club = clubs.get(row.club)}
            {#if club}
              <tr class:accent={i === 0}>
                <td>{i + 1}</td>
                <td>
                  <strong>{club.name}</strong>
                  <small class="mobile muted">
                    {row.wins}勝{row.losses}敗　個人の合計 {row.boardWins}勝{row.boardLosses}敗
                  </small>
                  <small class="mobile muted">相手の勝数 {row.tie}</small>
                  {#if i < 3 && ended}
                    <details>
                      <summary>選手別の賞状</summary>
                      {#each club.members as p, j}
                        <button
                          class="link"
                          disabled={busy}
                          onclick={() =>
                            download(
                              i,
                              names.get(p) || '',
                              event.name + '　' + club.name + ' ' + event.roles[j],
                            )}
                        >
                          <Download size={16} />{event.roles[j]}　{names.get(p)}
                        </button>
                      {/each}
                    </details>
                  {/if}
                </td>
                <td class="desktop">{row.wins}</td><td class="desktop">{row.losses}</td><td
                  class="desktop"
                >
                  {row.boardWins}
                </td><td class="desktop">
                  {row.boardLosses}
                </td><td class="desktop">{row.tie}</td>
                {#if ended}<td>
                    {#if i < 3}
                      <button
                        disabled={busy}
                        onclick={() => download(i, club.name + ' 一同', event.name + '　団体戦')}
                      >
                        <Download size={16} />PDF
                      </button>
                    {/if}
                  </td>{/if}
              </tr>
            {/if}
          {/each}
        </tbody>
      </table>
    </div>
    <small class="muted">
      {event.mode === 'knockout'
        ? '勝ち進んだ回戦が同じ場合は、'
        : ''}クラブの勝数、個人の合計勝数、対戦相手の合計勝数、初期抽選順で順位を決めます。組み合わせによる不戦勝は個人の合計勝数に含めません。
    </small>
    <h2>選手ごとの成績</h2>
  {/if}
  <div class="scroll">
    <table>
      <thead>
        <tr>
          {#if team}<th class="desktop">クラブ</th><th>役割</th>{:else}<th>順位</th>{/if}
          <th>名前</th><th>勝</th><th>敗</th>
          {#if !team}<th class="desktop">相手の勝数</th>{#if ended}<th>賞状</th>{/if}{/if}
        </tr>
      </thead>
      <tbody>
        {#each event.standings as row, i (row.user.id)}
          <tr class:accent={!team && i === 0}>
            {#if team}
              <td class="desktop">{assignments.get(row.user.id)?.club}</td><td class="role">
                {assignments.get(row.user.id)?.role}
              </td>
            {:else}
              <td>{i + 1}</td>
            {/if}
            <td>
              {names.get(row.user.id)}
              <small class="mobile muted">
                {team ? assignments.get(row.user.id)?.club : '相手の勝数 ' + row.tie}
              </small>
            </td><td>{row.wins}</td><td>{row.losses}</td>
            {#if !team}
              <td class="desktop">{row.tie}</td>
              {#if ended}
                <td>
                  {#if i < 3}<button
                      disabled={busy}
                      onclick={() => download(i, row.user.name, event.name)}
                    >
                      <Download size={16} />PDF
                    </button>{/if}
                </td>
              {/if}
            {/if}
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
  {#if !team}<small class="muted">
      {event.mode === 'knockout'
        ? '勝ち進んだ回戦が同じ場合は、'
        : ''}勝数、対戦相手の合計勝数、初期抽選順で順位を決めます。
    </small>{/if}
</section>

<style>
  th,
  .role,
  td:has(button:not(.link)) {
    white-space: nowrap;
  }
  .mobile {
    display: none;
  }
  @media (max-width: 767px) {
    .mobile {
      display: block;
    }
    .desktop {
      display: none;
    }
    .role {
      padding-right: 12px;
    }
  }
  details {
    font-size: var(--sm);
    color: var(--text);
  }
  details button.link {
    text-align: left;
    display: flex;
    min-height: 40px;
  }
</style>
