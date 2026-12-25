<script lang="ts">
  import {
    featureDescriptions,
    hasRule,
    isClassic,
    openHandsLabel,
    type Settings,
  } from '../rules/types'
  import { composition } from './ruleSheet'
  import { replyRule } from './guide'
  import { allowedKinds, cardsOnly, penaltyText, ruleLabel } from './mode'
  import { closing, exchangeLabel, includedRules, usesDeck } from './setup'

  interface Props {
    settings: Settings
  }

  let { settings }: Props = $props()
  const included = $derived(includedRules(settings))
</script>

<div class="facts">
  <section>
    <h3>配札と進行</h3>
    <dl>
      <dt>配札</dt>
      <dd>
        {ruleLabel(settings, 'dealAll', featureDescriptions.dealAll.name, settings.handSize + '枚')}
      </dd>
      <dt>ドロー</dt>
      <dd>{ruleLabel(settings, 'draw', '1枚引ける')}</dd>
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
      <dt>{openHandsLabel}</dt>
      <dd>{settings.openHands ? 'あり' : 'なし'}</dd>
      {#if hasRule(settings, 'exchange')}
        <dt>再戦時の交換</dt>
        <dd>{exchangeLabel(settings)}</dd>
      {/if}
      <dt>終局</dt>
      <dd>{closing(settings)}</dd>
    </dl>
  </section>
  <section>
    <h3>{isClassic(settings) ? '出し方と特殊役' : '数の判定'}</h3>
    <dl>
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
      <dt>場への返し</dt>
      <dd>{replyRule(settings)}</dd>
      {#if isClassic(settings)}
        <dt>特殊役</dt>
        <dd>8切り・{featureDescriptions.spade3.name}・階段革命</dd>
      {:else if !cardsOnly(settings)}
        <dt>進数</dt>
        <dd>{settings.base}進数</dd>
        <dt>出せる数</dt>
        <dd>{allowedKinds(settings)}</dd>
        <dt>合成数出し</dt>
        <dd>{settings.allow.length ? ruleLabel(settings, 'factors') : '特殊役以外は必須'}</dd>
        <dt>{featureDescriptions.cut57.name}</dt>
        <dd>{hasRule(settings, 'cut57') ? '57で場を流す' : 'なし'}</dd>
        <dt>{featureDescriptions.revolution1729.name}</dt>
        <dd>{hasRule(settings, 'revolution1729') ? '1729で数の強さが逆転' : 'なし'}</dd>
      {/if}
      {#if included.includes('jokerCut')}<dt>{featureDescriptions.jokerCut.name}</dt>
        <dd>すぐに場が流れる。同じ人が3回連続で出すと失格</dd>{/if}
    </dl>
  </section>
  <section>
    <h3>デッキ</h3>
    <dl>
      <dt>デッキ数</dt>
      <dd>{settings.decks ? settings.decks + '組' : '人数に応じて自動調整'}</dd>
      <dt>札の内訳</dt>
      <dd class="number">{composition(settings)}</dd>
    </dl>
  </section>
</div>

<style>
  .facts {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(16rem, 100%), 1fr));
    gap: 24px;
  }
  dl {
    display: grid;
    grid-template-columns: min(7em, 40%) minmax(0, 1fr);
    gap: 4px 12px;
    margin-top: 8px;
  }
  dt {
    color: var(--muted);
  }
  dd {
    font-weight: 700;
  }
  h3 {
    font-size: var(--md);
  }
</style>
