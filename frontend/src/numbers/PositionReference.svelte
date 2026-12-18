<script lang="ts">
  import { onDestroy } from 'svelte'
  import { cardsOnly } from '../play/mode'
  import { extraDrawLabel } from '../play/draft'
  import type { MoveRecord } from '../rules/types'
  import { puzzleNotation } from './learn'
  import { PositionLab, label } from './position-lab'
  import PositionExample from './PositionExample.svelte'
  import { position, zoneName, type Content, type Recording } from './position'
  import type { Reference } from './position-drafts'

  export let value: Content
  export let source: Reference
  export let open: (recording: Recording) => void

  let analysis: PositionLab | undefined
  let checked: MoveRecord[] | undefined
  let first = -1
  let error = ''
  let stopped = ''
  let showAll = false
  const symbolsOnly = cardsOnly(value.settings)

  function describe(m: MoveRecord, onlyCards: boolean) {
    const parts: string[] = []
    if (m.action.type === 'play') {
      parts.push(m.penalty ? '誤宣言' : '受理')
      if (!onlyCards && m.value) parts.push(m.value)
    }
    if (m.drawn.length) parts.push(m.drawn.join(' ') + 'を引く')
    if (m.drawTo != null) parts.push(extraDrawLabel(m))
    if (m.giveTo != null) parts.push(zoneName(m.giveTo) + 'に渡す')
    if (m.clear) parts.push('場流し')
    if (m.revolution) parts.push('革命中')
    if (m.out) parts.push('上がり')
    return parts.join('・') || '変化なし'
  }

  function caption(m: MoveRecord) {
    if (m.action.type === 'draw') return 'ドロー'
    if (m.action.type === 'play') return puzzleNotation(m.action, source.symbolsOnly)
    if (m.action.type === 'leave') return '途中退出'
    if (m.action.type === 'timeout') return '時間切れ'
    return label(m, source.symbolsOnly)
  }
  function differs(before: MoveRecord, after: MoveRecord) {
    return describe(before, source.symbolsOnly) !== describe(after, symbolsOnly)
  }
  async function compare() {
    if (analysis) return
    analysis = new PositionLab()
    error = stopped = ''
    checked = undefined
    try {
      const result = await analysis.compare(position(value), source.log)
      checked = result.checked
      stopped = result.stopped
      first = checked.findIndex((m, i) => differs(source.log[i], m))
      if (first === -1 && stopped) first = checked.length
      showAll = first === -1
    } catch (e) {
      error = (e as Error).message
    } finally {
      analysis.close()
      analysis = undefined
    }
  }
  onDestroy(() => analysis?.close())
</script>

<section class="panel stack">
  <div class="spread">
    <h3>元の手順と照合</h3>
    <span class="number">{source.log.length}手</span>
  </div>
  <p>元の手を今の配置とルールで試します。手番が変わるか指せない手があれば、そこで止めます。</p>
  <small class="muted">
    最大32手。パス済みの席やドロー済みなど、元の局面より前の履歴は引き継ぎません。
  </small>
  <div class="row">
    <button disabled={!!analysis} on:click={compare}>
      {analysis ? '照合中…' : '同じ手順を試す'}
    </button>
    {#if checked?.length}
      <button on:click={() => checked && open({ log: checked, cursor: first < 0 ? 0 : first })}>
        {first >= 0 ? '違いの直前を検討' : '卓で検討'}
      </button>
    {/if}
  </div>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if checked}
    <strong role="status">
      {#if first >= 0}
        {first + 1}手目で違いが出ました。
      {:else}
        {checked.length}手の判定と引いた札は同じでした。
      {/if}
    </strong>
    {#if first >= 0}
      <label class="check"><input type="checkbox" bind:checked={showAll} />一致した手も表示</label>
    {/if}
  {:else}
    <small>最初の手　{zoneName(source.log[0].seat)}　{caption(source.log[0])}</small>
  {/if}
  {#if checked}
    <div class="history">
      {#each source.log as m, i}
        {@const after = checked[i]}
        {@const different = !after || differs(m, after)}
        {#if (after || (i === checked.length && stopped)) && (different || showAll)}
          <section class="stack step">
            <div class="row">
              <strong class="number">{i + 1}手目　{zoneName(m.seat)}　{caption(m)}</strong>
              {#if different}<small class="warning">{after ? '変化' : 'ここで停止'}</small>{/if}
            </div>
            <div class="pair number">
              <span>元の手順</span><span>{describe(m, source.symbolsOnly)}</span>
              <span>編集後</span><span>{after ? describe(after, symbolsOnly) : stopped}</span>
            </div>
            {#if after}
              <div>
                <button
                  class="link"
                  on:click={() => checked && open({ log: checked, cursor: i + 1 })}
                >
                  {i + 1}手目の後を検討
                </button>
              </div>
            {/if}
            {#if different && m.action.type === 'play'}
              <PositionExample setup={position(value)} log={source.log} at={i} />
            {/if}
          </section>
        {/if}
      {/each}
    </div>
  {/if}
</section>

<style>
  .stack {
    gap: 12px;
  }
  .history {
    max-height: 480px;
    overflow: auto;
    padding: 4px;
  }
  .step {
    border-top: 2px solid var(--line);
    padding: 12px 0;
    gap: 8px;
  }
  .pair {
    display: grid;
    grid-template-columns: max-content minmax(0, 1fr);
    gap: 4px 12px;
    font-size: var(--sm);
  }
</style>
