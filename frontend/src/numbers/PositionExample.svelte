<script lang="ts">
  import { onDestroy } from 'svelte'
  import { openRuleEditor } from '../rules/launch'
  import type { Scenario } from '../rules/samples'
  import type { Action, MoveRecord, View } from '../rules/types'
  import type { Position } from '../play/api'
  import { PositionLab } from './position-lab'
  import { example } from './position-scenario'

  export let setup: Position
  export let log: MoveRecord[]
  export let at: number
  export let proposed: { action: Action; view: View } | undefined = undefined
  export let busy = false
  export let save: (() => void) | undefined = undefined

  let sample: Scenario | undefined
  let progress = ''
  let error = ''
  let worker: PositionLab | undefined
  onDestroy(() => worker?.close())
  async function prepare() {
    if (sample || worker) return
    error = ''
    progress = '直前の局面を取り出しています…'
    worker = new PositionLab()
    try {
      if (proposed) {
        sample = example(proposed.view, { seat: proposed.view.turn, action: proposed.action })
        return
      }
      const initial = await worker.start(setup)
      let prior = initial.view
      if (at) {
        await worker.follow(
          [],
          log.slice(0, at),
          (n) => (progress = n + ' / ' + at + '手を再現中…'),
        )
        const state = await worker.ask<{ view: View }>('seek', { index: at })
        prior = state.view
      }
      sample = example(prior, log[at])
    } catch (e) {
      error = (e as Error).message
    } finally {
      worker.close()
      worker = undefined
      progress = ''
    }
  }
  function launch(keep: boolean) {
    if (!sample || busy) return
    try {
      if (keep) save?.()
      openRuleEditor(setup.settings, 'edit', '', setup.hands.length, sample)
    } catch (e) {
      error = (e as Error).message
    }
  }
</script>

<details on:toggle={(e) => e.currentTarget.open && prepare()}>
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
      <small class="muted">
        ルール作成でこの1手を比較します。第1席の手として扱い、未指定のスートはスペードになります。他の札の中身や席順は引き継ぎません。
      </small>
      {#if save}
        <small>
          保存できるのは今の手順だけです。残したい別の手順は先に下書きに保存してください。
        </small>
      {/if}
      <div class="row">
        {#if save}
          <button disabled={busy} on:click={() => launch(true)}>手順を保存して比較へ</button>
        {/if}
        <button disabled={busy} on:click={() => launch(false)}>
          {save ? '保存せずに比較へ' : 'ルールの比較を開く'}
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
