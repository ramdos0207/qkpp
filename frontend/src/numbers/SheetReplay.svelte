<script lang="ts">
  import { onDestroy, untrack } from 'svelte'
  import { presets } from '../rules/types'
  import HandFlow from '../play/HandFlow.svelte'
  import { inspectScore } from './api'
  import { download } from './board'
  import { PositionLab } from './position-lab'
  import {
    defaultHands,
    placement,
    initialHand,
    withDeal,
    type HandInput,
    type Score,
    type ScorePreset,
  } from './sheet'
  import { recreate, type Recreated } from './sheet-replay'
  import type { ReplaySelection } from './sheet-navigation'

  interface Props {
    score: Score
    text: string
    title: string
    index: number | undefined
    select: (n: number) => void
    resume: ReplaySelection | undefined
    remember: (selection: ReplaySelection) => void
  }

  let { score, text, title, index, select, resume, remember }: Props = $props()

  let hands = $state(untrack(() => resume?.hands ?? defaultHands(score)))
  let deck = $state(untrack(() => resume?.deck ?? score.deck))
  let rule: ScorePreset = $state(untrack(() => resume?.rule ?? 'standard'))
  let active = $state<PositionLab>()
  let result: Recreated | undefined = $state(untrack(() => resume?.checked))
  let progress = $state(0)
  let error = $state('')
  const limit = $derived(Math.min(score.steps.length, 512))
  const choices = Object.entries(presets).filter(([id]) => id !== 'classic')
  const incomplete = $derived(score.people.some((p) => !p.hand && !p.out))
  let expanded = $state(untrack(() => resume?.expanded ?? incomplete))

  function prepare(inputs: HandInput[], pile: string, rules: ScorePreset) {
    try {
      return { value: placement(score, inputs, pile, rules) }
    } catch (e) {
      return { error: (e as Error).message }
    }
  }
  function preview(i: number, item: HandInput) {
    try {
      return initialHand(score, i, item).join('')
    } catch {
      return ''
    }
  }
  function change(i: number, from: HandInput['from']) {
    if (hands[i].from === from) return
    const old = hands[i]
    hands[i] = { from, text: from === 'start' ? preview(i, old) || score.people[i].hand : '' }
  }
  async function check() {
    const position = setup.value
    if (!position || active) return
    progress = 0
    const lab = new PositionLab()
    active = lab
    error = ''
    result = undefined
    try {
      result = await recreate(lab, position, score, (n) => (progress = n))
    } catch (e) {
      if (active === lab) error = (e as Error).message
    } finally {
      lab.close()
      if (active === lab) active = undefined
    }
  }
  function cancel() {
    active?.close()
    active = undefined
  }
  function analyze(cursor: number) {
    if (!checked || cursor < 0 || cursor > checked.log.length) return
    remember({ hands, deck, rule, expanded, checked })
    inspectScore($state.snapshot(checked.position), $state.snapshot({ log: checked.log, cursor }))
  }

  onDestroy(cancel)
  const setup = $derived(prepare(hands, deck, rule))
  const checked = $derived(
    result && JSON.stringify(result.position) === JSON.stringify(setup.value) ? result : undefined,
  )
  const count = $derived(checked?.log.length ?? 0)
  const next = $derived(score.steps[count])
  const focus = $derived(index === undefined ? undefined : score.steps[index])
</script>

<div class="stack">
  <h3>卓で検討する</h3>
  <label class="field">
    検討に使うルール
    <select bind:value={rule} disabled={!!active}>
      {#each choices as [id, name]}<option value={id}>{name}</option>{/each}
    </select>
  </label>
  <details bind:open={expanded}>
    <summary>配札と山札を指定　{score.people.length}人</summary>
    <div class="stack inputs">
      {#each score.people as person, i}
        {@const hand = preview(i, hands[i])}
        <div class="stack player">
          <strong>第{i + 1}席　{person.name}{person.out ? '（上がり）' : ''}</strong>
          <div class="hand">
            <select
              aria-label={person.name + 'の手札の時点'}
              value={hands[i].from}
              disabled={!!active}
              onchange={(e) => change(i, e.currentTarget.value === 'start' ? 'start' : 'end')}
            >
              <option value="start">最初の手札</option>
              <option value="end">残った札</option>
            </select>
            <input
              class="number"
              placeholder={hands[i].from === 'end' && person.out ? '残りなし' : '例　QK257'}
              disabled={!!active || (hands[i].from === 'end' && person.out)}
              maxlength="256"
              aria-label={person.name + (hands[i].from === 'start' ? 'の最初の手札' : 'の残った札')}
              bind:value={hands[i].text}
              spellcheck="false"
            />
          </div>
          {#if hand}
            <small class="number">配札 {hand.length}枚　{hand}</small>
          {/if}
        </div>
      {/each}
      <label class="field">
        最初の山札（左から引く）
        <input
          class="number"
          bind:value={deck}
          maxlength="2048"
          disabled={!!active}
          placeholder="空の山札"
        />
      </label>
      <small>未使用の札は末尾へ足してください。</small>
      <div class="row">
        <button
          class="link"
          disabled={!!active || deck === score.deck}
          onclick={() => (deck = score.deck)}
        >
          引いた順に戻す
        </button>
        <button class="link" disabled={!!active} onclick={() => (hands = defaultHands(score))}>
          配札を元に戻す
        </button>
      </div>
    </div>
  </details>
  {#if !expanded && deck !== score.deck}
    <small class="muted">検討用に山札を変更しました。</small>
  {/if}
  {#if !setup.value}
    <p class="warning">{setup.error}</p>
  {:else}
    <div class="row">
      {#if active}
        <span role="status">照合中　{progress} / {limit}手</span>
        <button onclick={cancel}>中止</button>
      {:else if !checked}
        <button onclick={check}>手順を再現</button>
      {/if}
      {#if !active}
        <button
          class="link"
          onclick={() =>
            setup.value &&
            download(withDeal(text, score, setup.value), (title || '対局') + ' 配札つき')}
        >
          配札つきで数譜を保存
        </button>
      {/if}
    </div>
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if checked}
    <strong role="status">{count} / {score.steps.length}手を再現しました。</strong>
    {#if count}
      {#key checked.log}
        <HandFlow
          local={{
            log: checked.log,
            remaining: checked.remaining,
            names: score.people.map((p) => p.name),
            settings: checked.position.settings,
            initialRevolution: checked.position.revolution,
            firstSeat: checked.position.turn,
            jump: analyze,
          }}
        />
      {/key}
    {/if}
    {#if checked.stopped && next}
      <p class="warning">
        {next.line}行目　{score.people[next.seat].name}　{next.text}<br />{checked.stopped}
      </p>
      <div class="row">
        <button class="link" onclick={() => select(count)}>止まった手を見る</button>
      </div>
    {/if}
    <div class="row">
      {#if count === 0}
        <button onclick={() => analyze(0)}>初期配置を編集</button>
      {:else}
        {#if index !== undefined && index < count && focus}
          <button class="primary" onclick={() => index !== undefined && analyze(index)}>
            {index + 1}手目の直前を検討
          </button>
          <button onclick={() => index !== undefined && analyze(index + 1)}>
            {index + 1}手目の後を検討
          </button>
        {:else}
          <button class="primary" onclick={() => analyze(count)}>{count}手目の後を検討</button>
        {/if}
        {#if index !== 0}<button onclick={() => analyze(0)}>最初から検討</button>{/if}
      {/if}
    </div>
  {/if}
</div>

<style>
  .inputs {
    padding-top: 12px;
  }
  .player {
    gap: 4px;
  }
  .hand {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: 8px;
  }
  input,
  select {
    min-width: 0;
    width: 100%;
  }
</style>
