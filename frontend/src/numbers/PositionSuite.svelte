<script lang="ts">
  import { onDestroy } from 'svelte'
  import type { Position } from '../play/api'
  import { openRuleEditor } from '../rules/launch'
  import type { Scenario } from '../rules/samples'
  import type { Action, MoveRecord, View } from '../rules/types'
  import { zoneName } from './position'
  import { PositionLab } from './position-lab'
  import type { Checked } from './position-orders'
  import { declaration, example, extractExamples } from './position-scenario'

  interface Props {
    setup: Position
    log?: MoveRecord[]
    alternatives?: { view: View; checks: Checked[] }
    busy: boolean
    save?: () => void
  }

  let { setup, log = [], alternatives, busy, save }: Props = $props()

  type Choice = {
    index: number
    seat: number
    action: Action
    verdict: 'accept' | 'penalty' | 'reject'
    effect: string
  }
  const verdicts = { accept: '受理', penalty: '誤宣言', reject: '拒否' }
  const limit = 12
  let selected: number[] = $state([])
  let frozen: Scenario[] = $state([])
  let includeResult = $state(true)
  let expanded = $state(false)
  let status = $state('')
  let error = $state('')
  let analysis = $state<PositionLab>()

  function choice(check: Checked, index: number, view?: View): Choice {
    const { move, action } = check
    const effects = []
    if (move?.clear) effects.push('場流し')
    if (move?.out) effects.push('上がり')
    return {
      index,
      seat: view?.turn ?? move!.seat,
      action,
      verdict: !move ? 'reject' : move.penalty ? 'penalty' : 'accept',
      effect: effects.join('・'),
    }
  }
  function change(indexes: number[]) {
    if (analysis) return
    selected = indexes.slice(0, limit)
    frozen = []
    error = ''
  }
  function toggle(index: number) {
    change(selected.includes(index) ? selected.filter((i) => i !== index) : [...selected, index])
  }
  function stop() {
    analysis?.close()
    analysis = undefined
    status = ''
  }
  onDestroy(stop)

  async function prepare() {
    if (busy || analysis || !picked.length) return
    const lab = new PositionLab()
    analysis = lab
    status = '各手の直前の局面を取り出しています。'
    error = ''
    try {
      const rows = alternatives
        ? picked.map((item) => example(alternatives!.view, item))
        : await extractExamples(lab, setup, log, selected, (n) => {
            if (n % 10 === 0) status = n + '手目まで再現しました。'
          })
      if (analysis === lab) frozen = rows.map((row, i) => ({ ...row, expect: picked[i].verdict }))
    } catch (e) {
      if (analysis === lab) error = (e as Error).message
    } finally {
      if (analysis === lab) stop()
    }
  }

  function launch(keep: boolean) {
    if (busy || analysis || !frozen.length || frozen.length !== picked.length) return
    try {
      if (keep) save?.()
      const suite: Scenario[] = frozen.map((s) => (includeResult ? s : { ...s, expect: '' }))
      openRuleEditor(
        $state.snapshot(setup.settings),
        'edit',
        '',
        setup.hands.length,
        $state.snapshot(suite),
      )
    } catch (e) {
      error = (e as Error).message
    }
  }
  const choices = $derived(
    alternatives
      ? alternatives.checks.map((r, i) => choice(r, i, alternatives!.view))
      : log.flatMap((m, i) =>
          m.action.type === 'play' ? [choice({ action: m.action, move: m }, i)] : [],
        ),
  )
  const picked = $derived(choices.filter((item) => selected.includes(item.index)))
</script>

{#if choices.length}
  <details bind:open={expanded} ontoggle={(e) => !e.currentTarget.open && stop()}>
    <summary>{alternatives ? '並べ方を選んでルール比較へ' : '複数の手をルール比較へ'}</summary>
    {#if expanded}
      <div class="stack inset">
        <p>
          {alternatives
            ? '調べた並べ方'
            : '札を出した手'}から12件まで選びます。比較では1件ずつ独立した局面として扱います。
        </p>
        <div class="row">
          <button
            class="link"
            disabled={busy || !!analysis}
            onclick={() => change(choices.map((c) => c.index))}
          >
            {choices.length > limit ? '先頭12件' : 'すべて選ぶ'}
          </button>
          <button
            class="link"
            disabled={busy || !!analysis || !selected.length}
            onclick={() => change([])}
          >
            選択を解除
          </button>
        </div>
        <div class="list">
          {#each choices as item}
            {@const checked = selected.includes(item.index)}
            <label class="check" class:checked>
              <input
                type="checkbox"
                {checked}
                disabled={busy || !!analysis || (!checked && selected.length >= limit)}
                onchange={() => toggle(item.index)}
              />
              <span class="stack">
                <strong class="number">
                  {item.index + 1}{alternatives
                    ? '番'
                    : '手目　' + zoneName(item.seat)}　{declaration(item.action)}
                </strong>
                <span>{verdicts[item.verdict]}{item.effect ? '・' + item.effect : ''}</span>
              </span>
            </label>
          {/each}
        </div>
        {#if error}<p class="error" role="alert">{error}</p>{/if}
        {#if analysis}
          <small role="status">{status}</small>
          <button onclick={stop}>中止</button>
        {:else if !frozen.length}
          <button disabled={busy || !picked.length} onclick={prepare}>
            選んだ{picked.length}件を確認
          </button>
        {:else}
          <div class="list">
            {#each frozen as row, i}
              <div class="summary number">
                <strong>{i + 1}.　場　{row.field || '空'}　出す手　{row.play}</strong>
                <p>
                  手札{row.hand}枚　山札{row.remaining}枚{row.drew
                    ? '　ドロー済み'
                    : ''}{row.revolution ? '　革命中' : ''}
                </p>
              </div>
            {/each}
          </div>
          <label class="check">
            <input
              type="checkbox"
              bind:checked={includeResult}
            />元の受理・誤宣言・拒否を期待結果にする
          </label>
          {#if save}
            <button onclick={() => launch(true)} disabled={busy}>
              保存して{frozen.length}件を比較
            </button>
          {/if}
          <button onclick={() => launch(false)} disabled={busy}>
            {save ? '保存せずに' : ''}{frozen.length}件を比較
          </button>
        {/if}
      </div>
    {/if}
  </details>
{/if}

<style>
  .inset {
    padding: 12px 0;
  }
  .list {
    max-height: 240px;
    overflow: auto;
    padding: 4px;
  }
  .list label,
  .summary {
    display: flex;
    padding: 8px;
    border-bottom: 2px solid var(--line);
  }
  .summary {
    flex-direction: column;
  }
  .check .stack {
    gap: 0;
  }
  .checked {
    background: var(--subtle);
  }
</style>
