<script lang="ts">
  import type { Param, Settings } from '../rules/types'

  export let settings: Settings

  $: listedJokers = settings.deck.split(',').reduce((total, entry) => {
    const [count, rank] = entry.trim().split('*')
    return total + (rank === 'X' ? Number(count) : count === 'X' ? 1 : 0)
  }, 0)

  function describe(config: Settings, param: Param) {
    if (param.kind === 'list') {
      if (param.key === 'deck') return config.deck
      return Object.hasOwn(config.lists ?? {}, param.key) ? config.lists[param.key] : param.list
    }
    const value = Object.hasOwn(config.params, param.key) ? config.params[param.key] : param.default
    if (param.kind === 'boolean') return value ? 'あり' : 'なし'
    if (param.kind === 'integer') return String(value)
    if (param.kind === 'choice') return param.options?.[value]
    const options = param.kind === 'cards' ? Array.from('A23456789TJQKX') : param.options || []
    return options.filter((_, i) => value & (1 << i)).join('・') || 'なし'
  }
</script>

<details>
  <summary>ルールの詳細</summary>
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
    <dt>札</dt>
    <dd class="number">{settings.deck}</dd>
    <dt>ジョーカー</dt>
    <dd>{listedJokers || settings.jokers}枚 / 組</dd>
    <dt>手札公開</dt>
    <dd>{settings.openHands ? 'あり' : 'なし'}</dd>
    <dt>終局</dt>
    <dd>{settings.firstWin ? '最初の1人が上がる' : '全員の順位が決まる'}</dd>
  </dl>
  {#if settings.modules.length}
    <p class="muted">基本のルールに、次のルールを上から順に適用します。</p>
  {/if}
  {#each settings.modules as mod}
    <div class="rule">
      <h3>{mod.name}</h3>
      <small class="muted number">SHA-256　{mod.hash}</small>
      {#each mod.params as param}
        <p>{param.description}　<b class="number">{describe(settings, param)}</b></p>
      {/each}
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
  h3 {
    font-size: var(--md);
  }
  small {
    word-break: break-all;
  }
</style>
