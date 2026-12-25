<script lang="ts">
  import Card from '../../Card.svelte'
  import Avatar from '../../Avatar.svelte'
  import type { Player } from '../../play/api'
  import { clockText } from '../../play/draft'
  import type { EventView } from './types'

  interface Props {
    view: EventView
    players: Player[]
    seat: number
    bots: boolean[]
    bank: number[] | undefined
    remaining: number | undefined
    status: string
  }

  let { view, players, seat, bots, bank, remaining, status }: Props = $props()

  let list = $state<HTMLUListElement>()!
  const active = $derived(status || view.ranks.length ? -1 : view.turn)
  // Keep the current seat in view without moving the page or keyboard focus.
  $effect(() => {
    if (list && active >= 0) {
      const row = list.children[active] as HTMLElement
      if (row && row.offsetTop < list.scrollTop) list.scrollTop = row.offsetTop
      else if (row && row.offsetTop + row.offsetHeight > list.scrollTop + list.clientHeight)
        list.scrollTop = row.offsetTop + row.offsetHeight - list.clientHeight
    }
  })
</script>

<section aria-label="対局者">
  <h2>対局者</h2>
  <ul bind:this={list}>
    {#each view.names as name, i}
      {@const p = view.players[i]}
      {@const hand = view.hands[i]}
      {@const open = i !== seat ? hand.filter((c) => c.card !== '?') : []}
      {@const revealed = seat < 0 && open.length > 0 && open.length === hand.length}
      {@const time = bank ? clockText(i === active && remaining != null ? remaining : bank[i]) : ''}
      <li
        class:turn={active === i}
        class:out={!p.active}
        aria-current={active === i ? 'true' : undefined}
      >
        <div class="person">
          <div class="row">
            {#if players[i]?.iconUrl}<Avatar user={players[i]} size={28} />{/if}
            <b>{name}</b>
            {#if seat === i}<small>自分</small>{/if}
            {#if bots[i]}<span class="tag">bot</span>{/if}
            {#if active === i}<strong class="status-dot">手番</strong>{/if}
            {#if p.left}<b>退出</b>{:else if p.place}<b>{p.place}位</b>{/if}
            {#if view.seriesRanks?.[i]}<small>総合{view.seriesRanks[i]}位</small>{/if}
            {#if revealed && time}<b class="num">{time}</b>{/if}
          </div>
          <strong class="num count">{hand.length}<small>枚</small></strong>
        </div>
        {#if !revealed && (hand.length || bank)}
          <div class="person">
            <div class="backs" aria-hidden="true">
              {#each hand as _}
                <span><Card card="?" size={16} /></span>
              {/each}
            </div>
            {#if time}<b class="num">{time}</b>{/if}
          </div>
        {/if}
        {#each view.displays.filter((d) => d.position === 'player' && d.seat === i) as d}
          <span>{d.label ?? ''} {d.value ?? ''}</span>
        {/each}
        {#if open.length}
          <div
            role="group"
            aria-label={name + 'の公開手札'}
            class="public-hand scroll"
            class:revealed
          >
            {#each open as c}<Card card={c.card} size={32} />{/each}
          </div>
        {/if}
      </li>
    {/each}
  </ul>
</section>

<style>
  h2 {
    font-size: var(--md);
    margin-bottom: 8px;
  }
  ul {
    list-style: none;
    padding: 0;
    position: relative;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 4px;
    max-height: 48dvh;
    overflow: auto;
  }
  li {
    background: var(--surface);
    border-radius: var(--radius);
    padding: 8px 12px;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 4px;
    font-size: var(--sm);
    line-height: 1.4;
  }
  .out {
    color: var(--muted);
  }
  .turn {
    background: var(--subtle);
    border-left: 4px solid var(--accent);
    padding-left: 8px;
  }
  .person {
    display: flex;
    gap: 8px;
    align-items: center;
    justify-content: space-between;
  }
  .row {
    gap: 4px 8px;
  }
  .count {
    font-size: var(--xl);
  }
  .status-dot,
  small {
    font-size: var(--xs);
  }
  .count small {
    margin-left: 4px;
  }
  .backs,
  .public-hand {
    display: flex;
    min-width: 0;
  }
  .backs {
    padding-right: 8px;
  }
  .backs span {
    width: 12px;
    min-width: 0;
  }
  .backs :global(.card.back) {
    outline: none;
    border-width: 1px;
    border-radius: var(--radius);
    border-color: var(--bg);
  }
  .public-hand {
    gap: 4px;
  }
  /* A broadcast cannot scroll sideways to show the rest of a hand. */
  .revealed {
    flex-wrap: wrap;
  }
  ul:has(.revealed) {
    max-height: 64dvh;
  }
  @media (max-width: 767px) {
    h2 {
      display: none;
    }
    ul {
      grid-template-columns: repeat(2, minmax(0, 1fr));
      max-height: 24dvh;
    }
    ul:has(.revealed) {
      max-height: 36dvh;
    }
    li {
      padding: 4px 8px;
    }
    .turn {
      padding-left: 4px;
    }
    .count {
      font-size: var(--lg);
    }
    .row {
      gap: 4px;
      font-size: var(--xs);
    }
  }
</style>
