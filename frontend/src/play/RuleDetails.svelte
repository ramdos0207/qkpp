<script lang="ts">
  import { preset, type Settings } from '../rules/types'
  import { deck, parameter, ruleChanges, ruleDescription } from './setup'

  export let settings: Settings

  $: pack = deck(settings)
  $: changes = ruleChanges(preset(settings.preset), settings)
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
    {#if settings.preset === 'classic'}
      <dt>特殊役</dt>
      <dd>8切り・3スペ返し・階段革命</dd>
    {:else}
      <dt>進数</dt>
      <dd>{settings.base}進数</dd>
      <dt>出せる数</dt>
      <dd>
        {settings.allow
          .map((x) => ({ prime: '素数', composite: '合成数', semiprime: '半素数' })[x])
          .join('・')}
      </dd>
      <dt>合成数出し</dt>
      <dd>{settings.factors ? 'あり' : 'なし'}</dd>
      <dt>Xの1枚出し</dt>
      <dd>すぐに場が流れる</dd>
      <dt>57切り</dt>
      <dd>{settings.cut57 ? 'あり' : 'なし'}</dd>
      <dt>1729革命</dt>
      <dd>{settings.revolution1729 ? 'あり' : 'なし'}</dd>
      <dt>パス後</dt>
      <dd>{settings.lockPass ? '場流しまで待機' : '再び出せる'}</dd>
      <dt>山札補充</dt>
      <dd>
        {settings.refill === 'fifo'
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
    <dt>終局</dt>
    <dd>{settings.firstWin ? '最初の1人が上がる' : '全員の順位が決まる'}</dd>
  </dl>
  {#if settings.modules.length}
    <p class="muted">基本のルールに、次のルールを上から順に適用します。</p>
  {/if}
  {#each settings.modules as mod, i}
    <div class="rule">
      <h3>{i + 1}. {mod.name}</h3>
      {#if ruleDescription(mod)}<p>{ruleDescription(mod)}</p>{/if}
      {#each mod.params as param}
        <p>{param.description}　<b class="number">{parameter(settings, param)}</b></p>
      {/each}
      <details class="hash">
        <summary>ルールの識別子</summary>
        <small class="number">SHA-256　{mod.hash}</small>
      </details>
    </div>
  {/each}
</details>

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
  .hash {
    color: var(--muted);
    font-size: var(--xs);
  }
  h3 {
    font-size: var(--md);
  }
  small {
    word-break: break-all;
  }
</style>
