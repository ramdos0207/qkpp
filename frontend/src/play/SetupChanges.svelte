<script lang="ts">
  import { hasRule } from '../rules/types'
  import { accessLabels, clockLabel, type Room } from './api'
  import { ruleChanges } from './setup'

  export let room: Room

  // Keep only a comparison point for this visit. Do not persist a previous
  // chat, invitation key or the names of players who have already left.
  function snapshot(state: Room) {
    const cfg = state.config
    return {
      revision: state.setupRevision,
      ids: state.players.map((p) => p.uid),
      host: state.host,
      club: cfg.club,
      settings: cfg.settings,
      fields: {
        公開範囲: accessLabels[cfg.access],
        レート戦: cfg.ranked ? 'あり' : 'なし',
        時計: clockLabel(cfg.clock),
        定員: cfg.capacity ? cfg.capacity + '人' : '制限なし',
        先手:
          (hasRule(cfg.settings, 'diamondStart') ? 'ダイヤの3を優先・' : '') +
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
    if (a.ids.length !== b.ids.length || a.ids.some((id, i) => id !== b.ids[i]))
      lines.push('参加者・席順の変更')
    const old = a.settings
    const next = b.settings
    lines.push(...ruleChanges(old, next))
    if (JSON.stringify(old.modules) !== JSON.stringify(next.modules))
      lines.push('追加ルール・適用順の変更')
    else if (
      JSON.stringify(old.params) !== JSON.stringify(next.params) ||
      JSON.stringify(old.lists) !== JSON.stringify(next.lists)
    )
      lines.push('追加ルールの設定値の変更')
    return lines
  }

  let checked = snapshot(room)
  $: current = snapshot(room)
  $: if (room.me !== null && room.players[room.me].ready) checked = current
  $: changes = differences(checked, current)
</script>

{#if changes.length}
  <section role="status">
    <div class="spread">
      <b>待合室の変更</b>
      <button class="link" on:click={() => (checked = current)}>確認しました</button>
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
