<script lang="ts">
  import Card from '../Card.svelte'
  import Avatar from '../Avatar.svelte'
  import { prefs } from '../app'
  import { hasRule, type View } from '../rules/types'
  import { cardsOnly } from './mode'
  import { fieldHint } from './conditions'
  import { usesDeck } from './setup'
  import type { Config, Player, Timer } from './api'
  import { clockText, eventLabel, renderBase, status } from './draft'

  export let view: View
  export let config: Config
  export let players: Player[]
  export let timer: Timer | undefined = undefined
  export let now = 0
  export let me: number | null = null
  export let delayed = false
  export let paused = false
  export let syncing = false
  export let inspect: ((value: string) => void) | undefined = undefined
  export let quiz: { text: string; cards: string[]; title: string } | undefined = undefined
  export let stopwatch = ''
  export let subtitle = ''
  export let hint = ''
  export let hideDeck = false
  export let draw: (() => void) | undefined = undefined
  let width = 640

  $: field = view.field
  $: symbolsOnly = cardsOnly(config.settings)
  $: drawEnabled = hasRule(config.settings, 'draw')
  $: hasDeck = usesDeck(config.settings)
  $: base = config.settings.base
  $: latest = view.log.at(-1)
  $: mine = me === view.turn
  $: player = players[view.turn]
  $: left = timer?.deadline ? timer.deadline - Math.max(timer.since, now) : null
  $: size = Math.round(
    Math.min(
      width < 400 ? 44 : 52,
      Math.max(32, (width - 16) / Math.max(1, field?.cards.length ?? 1) - 8),
    ),
  )
  $: shown = field && !symbolsOnly ? renderBase(field.value, base) : ''
  $: jokers = field && !symbolsOnly ? declarations(field) : []
  function declarations(play: NonNullable<View['field']>) {
    let next = 0
    return play.cards.map((card) => (card === 'X' ? play.jokers[next++] : null))
  }
  $: guidance = hint || fieldHint(config.settings, view, $prefs.smartHints)
</script>

<div
  class="stage"
  class:compact={$prefs.tableDensity === 'compact'}
  class:adaptive={$prefs.tableDensity === 'auto'}
>
  {#if !quiz}
    <div class="players">
      {#each players as p, i (p.uid)}
        {@const role = status(view, i)}
        <div
          class="person"
          class:active={!syncing && !view.finished && i === view.turn}
          class:out={view.left.includes(i) || view.rank.includes(i)}
        >
          <div class="name">
            {#if !p.level && !p.guest}<span class="portrait">
                <Avatar user={p} size={28} />
              </span>{/if}
            {#if view.team}<span class="status">{i % 2 ? 'B' : 'A'}組</span>{/if}
            <b>{me === i ? 'あなた' : p.name}</b>
            {#if p.level && config.ranked}<span class="tag">bot</span>{/if}
            {#if role && role !== '手番'}<small class="status">{role}</small>{/if}
          </div>
          <div class="row">
            <strong class="num">{view.hands[i].length}枚</strong>
            {#if latest?.drawTo === i && latest.drawCount}
              <small class="status num">追加 +{latest.drawCount}枚</small>
            {/if}
            {#if config.clock.mode === 'fischer' && timer && !syncing && !view.finished && $prefs.liveClock}
              <small class="muted num">
                {clockText(i === view.turn && left !== null && !paused ? left : timer.bank[i])}
              </small>
            {/if}
          </div>
          {#if !inspect && i !== me && view.hands[i].some((c) => c !== '?')}
            <div class="public-hand scroll" role="group" aria-label={p.name + 'の公開手札'}>
              {#each view.hands[i].filter((c) => c !== '?') as card}
                <Card {card} size={28} />
              {/each}
            </div>
          {/if}
        </div>
      {/each}
    </div>
  {/if}
  <div class="felt" class:revolution={view.revolution && !quiz}>
    <div class="spread">
      <div class="heading" aria-live="polite">
        {#if quiz}
          <strong>{quiz.title}</strong>
        {:else if view.finished}
          <strong>終局</strong>
        {:else if syncing}
          <strong>最新の局面を確認中</strong>
        {:else if paused}
          <strong>休止中</strong>
        {:else}
          <strong class:own={mine}>{mine ? 'あなた' : player.name}の手番</strong>
          {#if delayed}<small>2手遅れ</small>{/if}
          {#if view.reverse}<small>逆回り</small>{/if}
          {#if view.noDraw && drawEnabled}<small>ドローなし</small>{/if}
          {#if view.revolution}<strong class="flip">革命中</strong>{/if}
        {/if}
      </div>
      {#if stopwatch}
        <b class="time num" role="timer">{stopwatch}</b>
      {:else if left !== null && !syncing && !paused && !view.finished && $prefs.liveClock}
        <b class="time num" class:urgent={left <= 10000} role="timer">{clockText(left)}</b>
      {/if}
    </div>
    <div class="field" bind:clientWidth={width}>
      {#if quiz}
        {#if quiz.cards.length}
          <div class="cards scroll">
            {#each quiz.cards as card}<Card {card} {size} />{/each}
          </div>
        {/if}
        <div
          class="value large num scroll"
          class:long={quiz.text.length > 10}
          role="group"
          aria-label="お題の値"
        >
          {quiz.text}
        </div>
      {:else if field}
        <div class="cards scroll">
          {#each field.cards as card, i}<Card {card} {size} joker={jokers[i]} />{/each}
        </div>
        {#if !symbolsOnly}
          <div class="value num scroll">
            {#if inspect && field.value !== 'X'}
              <button
                class="bare query"
                aria-label={shown + 'の性質を調べる'}
                on:click={() => inspect?.(field!.value)}
              >
                {shown}
              </button>
            {:else}
              {shown}
            {/if}
            {#if base !== 10 && field.value !== 'X'}<small>（{base}進数）</small>
              {#if $prefs.decimal}<small> = {field.value}</small>{/if}
            {/if}
          </div>
        {/if}
        <small class="rule">
          {#if view.finished}{view.team
              ? view.rank[0] % 2
                ? 'B組'
                : 'A組'
              : players[view.rank[0]]?.name}の勝ち
          {:else}{guidance}{/if}
        </small>
      {:else if view.finished}
        <strong>
          {view.team ? (view.rank[0] % 2 ? 'B組' : 'A組') : players[view.rank[0]]?.name}の勝ち
        </strong>
      {:else}
        <b class="empty-title">場は空です</b>
        <small>{guidance}</small>
      {/if}
    </div>
    <div class="foot">
      <div class="last scroll" aria-live="polite">
        {#if subtitle}{subtitle}
        {:else if latest}
          {players[latest.seat].name}　
          {#if latest.action.cards?.length}<b>
              {latest.action.cards?.map((c) => c[0]).join('')}
            </b>{/if}
          {eventLabel(latest, players)}
        {:else}
          配札完了
        {/if}
      </div>
      {#if !hideDeck && hasDeck}
        {#if draw}
          <button class="bare num deck" aria-label="山札から1枚引く" on:click={draw}>
            <span class="backs" aria-hidden="true"><Card card="?" size={20} /></span>
            山札 {view.remaining}枚
          </button>
        {:else}
          <small class="num deck">
            {#if view.remaining}<span class="backs" aria-hidden="true">
                <Card card="?" size={20} />
              </span>{/if}
            山札 {view.remaining}枚
          </small>
        {/if}
      {/if}
    </div>
  </div>
</div>

<style>
  .compact {
    --table-height: 140px;
    --field-height: 64px;
    --table-inset: 8px 12px;
    --seat-inset: 4px 8px;
  }
  .stage {
    min-width: 0;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 8px;
  }
  .players {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: stretch;
  }
  .person {
    flex: 1 1 144px;
    min-width: 0;
    padding: var(--seat-inset, 8px 12px);
    background: var(--surface);
    border-radius: var(--radius);
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 4px 12px;
    flex-wrap: wrap;
    font-size: var(--sm);
  }
  .person.active {
    background: var(--subtle);
    border-left: 4px solid var(--accent);
    padding-left: 8px;
    color: var(--accent);
  }
  .public-hand {
    flex: 1 1 100%;
    display: flex;
    gap: 4px;
    padding-block: 4px;
  }
  .person.out {
    color: var(--muted);
  }
  .name,
  .heading {
    display: flex;
    align-items: center;
    gap: 4px 8px;
    flex-wrap: wrap;
    min-width: 0;
  }
  .name small {
    font-size: var(--xs);
  }
  .status {
    font-weight: 700;
  }
  .felt {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: auto 1fr auto;
    gap: 4px;
    min-height: var(--table-height, 212px);
    background: var(--accent-fill);
    color: var(--on-accent);
    padding: var(--table-inset, 8px 24px);
    border-radius: var(--large-radius);
  }
  .heading {
    font-size: var(--md);
  }
  .felt.revolution {
    --accent-fill: var(--tertiary);
    --on-accent: var(--on-tertiary);
  }
  .heading strong {
    line-height: 1.4;
  }
  .own,
  .flip,
  .urgent {
    padding: 4px 8px;
    border-radius: var(--radius);
  }
  .own {
    background: var(--on-accent);
    color: var(--accent-fill);
  }
  .flip {
    border: 2px solid currentColor;
  }
  .time {
    font-size: var(--lg);
    line-height: 1.4;
  }
  .urgent {
    background: var(--yellow);
    color: #000;
  }
  .field {
    display: flex;
    flex-direction: column;
    justify-content: center;
    align-items: center;
    gap: 4px;
    min-height: var(--field-height, 112px);
    text-align: center;
  }
  .cards {
    display: flex;
    gap: 8px;
    min-width: 0;
    padding: 4px 0;
  }
  .value {
    line-height: 1.4;
    font-weight: 700;
    font-size: var(--xxl);
  }
  .value small {
    font-weight: 400;
    font-size: var(--sm);
  }
  button.query {
    display: inline;
    font: inherit;
    text-decoration: underline 2px;
    text-underline-offset: 4px;
    outline-color: var(--on-accent);
    outline-offset: -2px;
  }
  .empty-title {
    font-size: var(--lg);
  }
  .foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .deck {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  button.deck {
    padding: 4px 8px 4px 16px;
    margin: -4px -8px;
    color: inherit;
  }
  button.deck:focus-visible,
  button.deck:hover {
    outline: 2px solid var(--on-accent);
    outline-offset: 0;
  }
  .backs {
    display: inline-block;
    position: relative;
    isolation: isolate;
  }
  .backs::before,
  .backs::after {
    content: '';
    display: block;
    width: 20px;
    aspect-ratio: 63/88;
    position: absolute;
    bottom: 0;
    left: -4px;
    border-radius: 5px;
    background: var(--accent-fill);
    border: 2px solid var(--on-accent);
    z-index: -1;
  }
  .backs::before {
    left: -8px;
    z-index: -2;
  }
  .backs :global(.card.back) {
    border-color: var(--on-accent);
  }
  .last {
    white-space: nowrap;
    font-size: var(--sm);
    letter-spacing: 0;
    font-variant-numeric: tabular-nums;
  }
  .value.long {
    font-size: var(--lg);
  }
  .stage.compact .players:has(> :only-child) {
    display: none;
  }
  @media (max-width: 767px) {
    .adaptive {
      --table-height: 140px;
      --field-height: 64px;
      --table-inset: 8px 12px;
      --seat-inset: 4px 8px;
    }
    .stage.adaptive .players:has(> :only-child) {
      display: none;
    }
    .felt {
      padding: var(--table-inset, 12px);
      min-height: var(--table-height, 196px);
    }
    .field {
      min-height: var(--field-height, 100px);
    }
    .value {
      font-size: var(--xl);
    }
    .portrait {
      display: none;
    }
    .person {
      padding: var(--seat-inset, 8px);
      gap: 4px;
    }
    .cards {
      gap: 4px;
    }
  }
</style>
