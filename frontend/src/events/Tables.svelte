<script lang="ts">
  import { me } from '../app'
  import { type Change, type EventDetail, type Fixture } from './model'
  import Board from './Board.svelte'
  export let event: EventDetail
  export let host: boolean
  export let saving: boolean
  export let change: Change
  export let names: Map<string, string>
  let round = 0
  let mine = false
  let pending = false

  $: team = event.teamSize > 1
  $: bracket = event.mode === 'knockout'
  $: tables = new Map(event.tables.map((t) => [t.id, t]))
  $: clubs = new Map(event.teams.map((t) => [t.id, t.name]))
  $: owned = event.teams.find((t) => t.members.includes($me.id))?.id || $me.id
  $: visible = event.fixtures.filter(
    (f) => (!mine || f.sides.includes(owned)) && (!pending || !f.complete),
  )
  $: rounds = bracket
    ? Array.from({ length: event.round }, (_, i) => i + 1)
    : [round || event.round]
  $: groups = buckets(visible)
  function buckets(fixtures: Fixture[]) {
    const map = new Map<number, Fixture[]>()
    for (const f of fixtures) {
      const list = map.get(f.round) || []
      list.push(f)
      map.set(f.round, list)
    }
    return map
  }
</script>

<div class="row filters">
  {#if !bracket}
    <select aria-label="表示する回戦" bind:value={round}>
      <option value={0}>最新の回戦</option>
      {#each Array.from({ length: event.round }) as _, i}<option value={i + 1}>
          第{i + 1}回戦
        </option>{/each}
    </select>
  {/if}
  {#if event.joined}<label class="check">
      <input type="checkbox" bind:checked={mine} />{team ? '自分のクラブだけ' : '自分の対局だけ'}
    </label>{/if}
  {#if event.status === 'playing'}<label class="check">
      <input type="checkbox" bind:checked={pending} />未確定のみ
    </label>{/if}
</div>

<div class:bracket class:team class="page">
  {#each rounds as number}
    <section class="stack">
      <h2>第{number}回戦</h2>
      <div class="matches">
        {#each groups.get(number) || [] as fixture (fixture.id)}
          <article class="fixture stack" class:mine={fixture.sides.includes(owned)}>
            {#if fixture.sides.length === 1}
              <div class="spread">
                <b>{(team ? clubs : names).get(fixture.sides[0])}</b><span class="tag">不戦勝</span>
              </div>
            {:else}
              {#if team}
                <div class="pair">
                  <strong class:accent={fixture.winner === fixture.sides[0]}>
                    {clubs.get(fixture.sides[0])}
                  </strong>
                  <strong class="num">{fixture.wins[0]} – {fixture.wins[1]}</strong>
                  <strong class:accent={fixture.winner === fixture.sides[1]}>
                    {clubs.get(fixture.sides[1])}
                  </strong>
                </div>
                {#if fixture.winner}
                  <small class="accent">
                    {clubs.get(fixture.winner)}の勝利{fixture.complete
                      ? ''
                      : '（残りの卓は対局中）'}
                  </small>
                {/if}
              {/if}
              {#each fixture.tables as key (key)}
                {@const table = tables.get(key)}
                {#if table}
                  <Board {event} {table} {host} {saving} {change} {names} />
                {/if}
              {/each}
            {/if}
          </article>
        {:else}<small class="muted">該当する対戦はありません。</small>{/each}
      </div>
    </section>
  {/each}
</div>

<style>
  .filters select {
    width: auto;
  }
  .filters {
    gap: 8px 16px;
  }
  .matches {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(312px, 100%), 1fr));
    gap: 16px;
  }
  .team .matches {
    grid-template-columns: repeat(auto-fill, minmax(min(448px, 100%), 1fr));
  }
  .fixture {
    border: 2px solid var(--line);
    border-radius: var(--large-radius);
    padding: 16px;
    gap: 8px;
  }
  .fixture.mine {
    border-color: var(--accent);
  }
  .pair {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
    align-items: center;
    gap: 12px;
  }
  .pair strong:last-child {
    text-align: right;
  }
  .pair .num {
    font-size: var(--lg);
  }
  .bracket {
    flex-direction: row;
    overflow-x: auto;
    padding-bottom: 12px;
  }
  .bracket section {
    min-width: min(320px, 100%);
    flex: 1 0 0;
  }
  .bracket.team section {
    min-width: min(440px, 100%);
  }
  .bracket .matches {
    display: flex;
    flex-direction: column;
    justify-content: space-around;
    flex: 1;
  }
  @media (max-width: 767px) {
    .pair {
      font-size: var(--sm);
    }
    .fixture {
      padding: 12px;
    }
  }
</style>
