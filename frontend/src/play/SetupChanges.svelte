<script lang="ts">
  import { untrack } from 'svelte'
  import { ruleLabel } from './mode'
  import { accessLabels, clockLabel, levels, type Room } from './api'
  import { proposalChanges } from './setup'

  interface Props {
    room: Room
  }

  let { room }: Props = $props()

  // Keep only a comparison point for this visit. Do not persist a previous
  // chat, invitation key or the names of players who have already left.
  function snapshot(state: Room) {
    const cfg = state.config
    return {
      revision: state.setupRevision,
      ids: state.players.map((p) => p.uid),
      bots: state.players.map((p) => p.level),
      publications: state.players.map((p) =>
        p.botKind === 'published' ? p.name + ' v' + p.botVersion : '',
      ),
      host: state.host,
      club: cfg.club,
      settings: cfg.settings,
      fields: {
        プリセット: state.label,
        公開範囲: accessLabels[cfg.access],
        レート戦: cfg.ranked ? 'あり' : 'なし',
        観戦者への手札公開: cfg.spectatorHands ? 'あり' : 'なし',
        時計: clockLabel(cfg.clock),
        定員: cfg.capacity ? cfg.capacity + '人' : '最大16人',
        先手:
          ruleLabel(cfg.settings, 'diamondStart', 'ダイヤの3を優先・', '') +
          (cfg.first === null ? 'ランダム' : cfg.first + 1 + '席'),
        自分の席: (state.me ?? 0) + 1 + '席',
      },
    }
  }
  type Setup = ReturnType<typeof snapshot>
  function differences(a: Setup, b: Setup) {
    if (a.revision === b.revision) return []
    const lines: string[] = []
    for (const key of Object.keys(a.fields) as (keyof Setup['fields'])[]) {
      if (a.fields[key] !== b.fields[key])
        lines.push(key + '　' + a.fields[key] + ' → ' + b.fields[key])
    }
    if (a.club !== b.club) lines.push('公開先クラブの変更')
    if (a.host !== b.host) lines.push('ホストの交代')
    if (
      a.ids.length !== b.ids.length ||
      a.ids.some((id, i) => id !== b.ids[i] && (!a.bots[i] || !b.bots[i]))
    )
      lines.push('参加者・席順の変更')
    else
      a.bots.forEach((level, i) => {
        if (a.publications[i] !== b.publications[i])
          lines.push(
            i +
              1 +
              '席のbot　' +
              (a.publications[i] || levels[level]) +
              ' → ' +
              (b.publications[i] || levels[b.bots[i]]),
          )
        else if (level !== b.bots[i])
          lines.push(i + 1 + '席のbot　' + levels[level] + ' → ' + levels[b.bots[i]])
      })
    lines.push(...proposalChanges(a.settings, b.settings))
    return lines
  }

  let checked = $state(untrack(() => snapshot(room)))
  const current = $derived(snapshot(room))
  $effect(() => {
    if (room.me !== null && room.players[room.me].ready) checked = current
  })
  const changes = $derived(differences(checked, current))
</script>

{#if changes.length}
  <section role="status">
    <div class="spread">
      <b>待合室の変更</b>
      <button class="link" onclick={() => (checked = current)}>確認しました</button>
    </div>
    {#each changes as change}<p class="number">{change}</p>{/each}
  </section>
{/if}

<style>
  section {
    padding: 12px 16px;
    background: var(--surface);
    border-radius: var(--radius);
    font-size: var(--sm);
  }
  .spread {
    margin-bottom: 4px;
  }
</style>
