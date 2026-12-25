<script lang="ts">
  import { numberInfo } from '../app'
  import { replayPath } from '../play/replay'
  import { formula } from '../numbers/notation'
  import type { Sheet } from './model'
  interface Props {
    game: Sheet
  }

  let { game }: Props = $props()
  let all = $state(false)
  function describe(text: string) {
    if (text === '%') return 'パス'
    if (text === '% timeout') return '時間切れ'
    if (text === '% leave') return '退出'
    return formula(
      text
        .replace(/^D\(/, 'ドロー(')
        .replace(/^G\(/, '渡す(')
        .replace(/^S\(/, '捨てる(')
        .replace(/,P\(.*?\)/, '')
        .replace('#', ' 上がり')
        .replaceAll('|X=', '  X='),
    )
  }
</script>

{#if game.search}
  <div class="hits">
    {#each game.search.hits.slice(0, all ? 20 : 3) as hit}
      <div class="spread">
        <div class="row">
          <small class="muted">{hit.step}手目　{game.players[hit.player]?.name}</small>
          <span class="number" class:error={hit.penalty}>{describe(hit.text)}</span>
          {#if hit.penalty}<small class="error">誤宣言</small>{/if}
          {#if hit.number && hit.number !== hit.text && /^\d+$/.test(hit.number)}
            <button class="number link" title="数の詳細" onclick={() => numberInfo(hit.number)}>
              {hit.number}
            </button>
          {/if}
        </div>
        <div class="row">
          <a href={'#' + replayPath(game.id, hit.step - 1, true)}>直前から考える</a>
          <a href={'#' + replayPath(game.id, hit.step)}>手を見る</a>
        </div>
      </div>
    {/each}
    {#if game.search.hits.length > 3}
      <button class="link" onclick={() => (all = !all)}>
        {all ? '折りたたむ' : 'ほか' + (game.search.hits.length - 3) + '手を表示'}
      </button>
    {/if}
    {#if game.search.total > game.search.hits.length}
      <small class="muted">{game.search.total}手のうち先頭20手までです。</small>
    {/if}
  </div>
{/if}

<style>
  .hits {
    grid-column: 1/-1;
    display: grid;
    gap: 8px;
    background: var(--surface);
    padding: 12px;
    border-radius: var(--radius);
  }
  .hits > button {
    justify-self: start;
  }
  .row {
    min-width: 0;
  }
  .number {
    max-width: 100%;
    overflow: auto;
    white-space: nowrap;
  }
</style>
