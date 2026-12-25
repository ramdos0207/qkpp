<script lang="ts">
  import { onDestroy } from 'svelte'
  import { openRuleEditor } from '../rules/launch'
  import type { Scenario } from '../rules/samples'
  import type { Action, MoveRecord, View } from '../rules/types'
  import type { Position } from '../play/api'
  import { PositionLab } from './position-lab'
  import { example, extractExamples } from './position-scenario'

  interface Props {
    setup: Position
    log: MoveRecord[]
    at: number
    proposed?: { action: Action; view: View }
    busy?: boolean
    save?: () => void
  }

  let { setup, log, at, proposed, busy = false, save }: Props = $props()

  let sample = $state<Scenario>()
  let progress = $state('')
  let error = $state('')
  let analysis: PositionLab | undefined
  onDestroy(() => analysis?.close())
  async function prepare() {
    if (sample || analysis) return
    error = ''
    progress = '直前の局面を取り出しています…'
    analysis = new PositionLab()
    try {
      if (proposed) {
        sample = example(proposed.view, { seat: proposed.view.turn, action: proposed.action })
        return
      }
      const result = await extractExamples(
        analysis,
        setup,
        log,
        [at],
        (n) => (progress = n + ' / ' + at + '手を再現中…'),
      )
      sample = result[0]
    } catch (e) {
      error = (e as Error).message
    } finally {
      analysis.close()
      analysis = undefined
      progress = ''
    }
  }
  function launch(keep: boolean) {
    if (!sample || busy) return
    try {
      if (keep) save?.()
      openRuleEditor(
        $state.snapshot(setup.settings),
        'edit',
        '',
        setup.hands.length,
        $state.snapshot([sample]),
      )
    } catch (e) {
      error = (e as Error).message
    }
  }
</script>

<details ontoggle={(e) => e.currentTarget.open && prepare()}>
  <summary>{proposed ? 'この手をルール比較へ' : at + 1 + '手目でルールを試す'}</summary>
  <div class="stack">
    {#if progress}<small role="status">{progress}</small>{/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    {#if sample}
      <div class="number example">
        <b>場</b><span>{sample.field || '空'}</span>
        <b>出した札</b><span>{sample.play}</span>
      </div>
      <div class="row">
        <small>手札{sample.hand}枚</small>
        <small>山札{sample.remaining}枚</small>
        {#if sample.drew}<small>ドロー済み</small>{/if}
        {#if sample.revolution}<small>革命中</small>{/if}
      </div>
      <div class="row">
        {#if save}
          <button disabled={busy} onclick={() => launch(true)}>保存して比較</button>
        {/if}
        <button disabled={busy} onclick={() => launch(false)}>
          {save ? '保存せずに比較' : 'ルール比較を開く'}
        </button>
      </div>
    {/if}
  </div>
</details>

<style>
  .stack {
    padding-top: 12px;
    gap: 8px;
  }
  .example {
    display: grid;
    grid-template-columns: max-content minmax(0, 1fr);
    gap: 4px 12px;
  }
</style>
