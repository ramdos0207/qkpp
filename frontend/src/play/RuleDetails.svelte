<script lang="ts">
  import { hasRule, isClassic, preset, type Preset, type Settings } from '../rules/types'
  import RuleSheet from './RuleSheet.svelte'
  import { allowedKinds, cardsOnly, penaltyText, ruleLabel } from './mode'
  import { closing, deck, exchangeLabel, includedRules, ruleChanges, usesDeck } from './setup'

  export let settings: Settings
  export let against: Preset | undefined = undefined
  export let showChanges = true

  $: pack = deck(settings)
  $: changes = !showChanges ? [] : ruleChanges(preset(settings.preset), settings)
  $: included = includedRules(settings)
</script>

<details>
  <summary>ルールの詳細</summary>
  {#if changes.length}
    <section class="rule">
      <h3>公式から変更した設定</h3>
      {#each changes as text}<p class="number">{text}</p>{/each}
    </section>
  {/if}
  <dl>
    <dt>配札</dt>
    <dd>{ruleLabel(settings, 'dealAll', '全札配り', settings.handSize + '枚')}</dd>
    <dt>出す札</dt>
    <dd>
      {isClassic(settings)
        ? ruleLabel(
            settings,
            'classicGroups',
            ruleLabel(settings, 'stairs', '組・階段', '同じ数字の組'),
          )
        : '数を作る'}
    </dd>
    {#if isClassic(settings)}
      <dt>特殊役</dt>
      <dd>8切り・3スペ返し・階段革命</dd>
    {:else if !cardsOnly(settings)}
      <dt>進数</dt>
      <dd>{settings.base}進数</dd>
      <dt>出せる数</dt>
      <dd>{allowedKinds(settings)}</dd>
      <dt>合成数出し</dt>
      <dd>{ruleLabel(settings, 'factors')}</dd>
      <dt>57切り</dt>
      <dd>{hasRule(settings, 'cut57') ? 'あり' : 'なし'}</dd>
      <dt>1729革命</dt>
      <dd>{hasRule(settings, 'revolution1729') ? 'あり' : 'なし'}</dd>
    {/if}
    {#if included.includes('jokerCut')}<dt>Xの1枚出し</dt>
      <dd>すぐに場が流れる</dd>{/if}
    <dt>ドロー</dt>
    <dd>{ruleLabel(settings, 'draw')}</dd>
    <dt>パス後</dt>
    <dd>{ruleLabel(settings, 'passLock', '場流しまで待機', '再び出せる')}</dd>
    <dt>誤宣言</dt>
    <dd>{penaltyText(settings)}</dd>
    {#if usesDeck(settings)}
      <dt>山札補充</dt>
      <dd>
        {!hasRule(settings, 'refill')
          ? 'なし'
          : settings.refill === 'fifo'
            ? '古い順'
            : settings.refill === 'shuffle'
              ? 'シャッフル'
              : 'なし'}
      </dd>
    {/if}
    <dt>デッキ数</dt>
    <dd>{settings.decks || '自動'}</dd>
    <dt>1組{pack.perDeck}枚</dt>
    <dd class="number">{settings.deck}</dd>
    <dt>ジョーカー</dt>
    <dd>{pack.jokers}枚 / 組</dd>
    <dt>手札公開</dt>
    <dd>{settings.openHands ? 'あり' : 'なし'}</dd>
    {#if hasRule(settings, 'exchange')}
      <dt>再戦時の交換</dt>
      <dd>{exchangeLabel(settings)}</dd>
    {/if}
    <dt>終局</dt>
    <dd>{closing(settings)}</dd>
  </dl>
</details>
<RuleSheet {settings} {against} />

<style>
  details {
    font-size: var(--sm);
  }
  dl {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: 8px 16px;
    margin-block: 12px;
  }
  dt {
    color: var(--muted);
  }
  dd {
    font-weight: 700;
  }
  .rule {
    margin-top: 12px;
  }
  h3 {
    font-size: var(--md);
  }
</style>
