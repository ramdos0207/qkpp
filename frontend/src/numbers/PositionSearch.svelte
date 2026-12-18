<script lang="ts">
  import { onDestroy } from 'svelte'
  import Card from '../Card.svelte'
  import { cardsOnly } from '../play/mode'
  import Played from '../play/Played.svelte'
  import type { Position, Send } from '../play/api'
  import type { View } from '../rules/types'
  import { PositionLab } from './position-lab'
  import { zoneName } from './position'
  import {
    orders,
    filters,
    maxOrders,
    resultLabel,
    type Picked,
    type Checked,
  } from './position-orders'
  import PositionExample from './PositionExample.svelte'
  import PositionSuite from './PositionSuite.svelte'

  export let setup: Position
  export let view: View
  export let busy: boolean
  export let send: Send
  export let save: (() => void) | undefined

  const symbolsOnly = cardsOnly(setup.settings)
  const groups = filters(view.revolution)
  const perPage = 6
  let expanded = false
  let picked: Picked[] = []
  let checked: Checked[] = []
  let analysis: PositionLab | undefined
  let status = ''
  let page = 0
  let filter = 0
  let error = ''
  $: possibilities = orders(picked, symbolsOnly)
  $: matches = checked.filter(groups[filter].matches)
  $: rows = matches.slice(page * perPage, (page + 1) * perPage)

  function clearResults() {
    status = error = ''
    filter = page = 0
    checked = []
  }
  function toggle(index: number) {
    if (analysis) return
    const has = picked.some((p) => p.index === index)
    if (!has && picked.length >= 5) return
    picked = has
      ? picked.filter((p) => p.index !== index)
      : [...picked, { index, card: view.hands[view.turn][index], as: null }]
    clearResults()
  }
  function stop(message = '') {
    analysis?.close()
    analysis = undefined
    status = message
  }
  onDestroy(() => stop())
  async function run() {
    if (analysis || !possibilities?.length) return
    if (view.log.length >= 512) {
      error = '検討は512手までです。手を戻してから試してください。'
      return
    }
    const actions = possibilities
    const active = new PositionLab()
    analysis = active
    error = ''
    status = '配置を準備しています…'
    const timeout = setTimeout(() => {
      if (analysis === active) stop('計算を一時停止しました。残りは続きから調べられます。')
    }, 12000)
    try {
      await active.start(setup)
      await active.follow([], view.log, (n) => {
        if (n % 10 === 0) status = n + ' / ' + view.log.length + '手を再現中…'
      })
      for (let i = checked.length; i < actions.length; i += 20) {
        if (active !== analysis) return
        if (i % 10 === 0) status = i + 1 + ' / ' + actions.length + '通り目を確認中…'
        const result = await active.ask<Checked[]>('probe', {
          index: view.log.length,
          actions: actions.slice(i, i + 20),
        })
        if (active !== analysis) return
        checked = [...checked, ...result]
      }
      status = actions.length + '通りをすべて確認しました。'
    } catch (e) {
      if (analysis === active) {
        error = (e as Error).message
        status = ''
      }
    } finally {
      clearTimeout(timeout)
      active.close()
      if (active === analysis) analysis = undefined
    }
  }
</script>

<details
  bind:open={expanded}
  on:toggle={(e) => {
    if (!e.currentTarget.open && analysis) stop('計算を一時停止しました。')
  }}
>
  <summary>札を選んで並べ方を調べる</summary>
  {#if expanded}
    <div class="stack inset">
      <p>
        手番の{zoneName(
          view.turn,
        )}から1〜5枚を選びます。選んだ札を全部使い、式を付けずに今の場へ出す手を調べます。
      </p>
      <div class="row cards">
        {#each view.hands[view.turn] as card, index}
          {@const selected = picked.some((p) => p.index === index)}
          <button
            class="bare"
            aria-pressed={selected}
            disabled={!!analysis || busy || (!selected && picked.length >= 5)}
            on:click={() => toggle(index)}
          >
            <Card {card} size={40} {selected} />
          </button>
        {/each}
      </div>
      {#if picked.length > 1 && !symbolsOnly}
        {#each picked as p}
          {#if p.card === 'X'}
            <label class="field">
              手札の{p.index + 1}枚目のX
              <select disabled={!!analysis || busy} bind:value={p.as} on:change={clearResults}>
                <option value={null}>0〜13をすべて調べる</option>
                {#each Array(14) as _, n}<option value={n}>{n}に固定</option>{/each}
              </select>
            </label>
          {/if}
        {/each}
      {/if}
      <div class="spread">
        <b>{picked.length}枚選択中</b>
        <button
          class="link"
          disabled={!picked.length || !!analysis}
          on:click={() => {
            picked = []
            clearResults()
          }}
        >
          選択を解除
        </button>
      </div>
      {#if !possibilities}
        <p class="warning">
          {maxOrders}通りを超えました。Xの値を固定するか、選ぶ札を減らしてください。
        </p>
      {:else if picked.length && !possibilities.length}
        <p class="warning">先頭が0になります。Xの値を変更してください。</p>
      {:else if possibilities.length}
        <small class="muted">
          同じ並びと同じ宣言はまとめます。スートの違う札は区別します。判定はサーバーで行います。
        </small>
        {#if analysis}
          <div><button on:click={() => stop('一時停止しました。')}>一時停止</button></div>
        {:else if checked.length < possibilities.length}
          <div>
            <button disabled={busy} on:click={run}>
              {checked.length
                ? '残り' + (possibilities.length - checked.length) + '通りを調べる'
                : possibilities.length + '通りを調べる'}
            </button>
          </div>
        {/if}
      {/if}
      {#if status}<small role="status">{status}</small>{/if}
      {#if error}<small class="error" role="alert">{error}</small>{/if}
      {#if checked.length}
        {#if !analysis && checked.length > 1}
          <PositionSuite {setup} {busy} alternatives={{ view, checks: checked }} {save} />
        {/if}
        <label class="field">
          判定で絞り込む
          <select bind:value={filter} on:change={() => (page = 0)}>
            {#each groups as group, i}
              <option value={i}>{group.name}（{checked.filter(group.matches).length}件）</option>
            {/each}
          </select>
        </label>
        {#if matches.length > perPage}
          <div class="spread">
            <button disabled={!page} on:click={() => page--}>前へ</button>
            <small>{page * perPage + 1}〜{page * perPage + rows.length} / {matches.length}</small>
            <button disabled={(page + 1) * perPage >= matches.length} on:click={() => page++}>
              次へ
            </button>
          </div>
        {/if}
        {#each rows as result (result)}
          <section class="stack order">
            <div class="spread">
              <b class:error={!result.move || result.move.penalty}>
                {resultLabel(result, view.revolution)}
              </b>
              {#if result.move}
                <button
                  disabled={busy || !!analysis}
                  on:click={() => send('action', { index: view.log.length, action: result.action })}
                >
                  この手を試す
                </button>
              {/if}
            </div>
            <Played action={result.action} classic={symbolsOnly} base={setup.settings.base} />
            {#if result.action.jokers?.length}<small>
                Xの値　{result.action.jokers.join('、')}
              </small>{/if}
            {#if result.rejected}<small>{result.rejected}</small>{/if}
            <PositionExample
              {setup}
              log={view.log}
              at={view.log.length}
              proposed={{ action: result.action, view }}
              {save}
              busy={busy || !!analysis}
            />
          </section>
        {:else}
          <p>確認した範囲にこの判定の手はありません。</p>
        {/each}
      {/if}
    </div>
  {/if}
</details>

<style>
  .inset {
    padding: 12px 0;
    gap: 12px;
  }
  .cards {
    gap: 4px;
    padding-top: 8px;
    max-height: 240px;
    overflow: auto;
  }
  .order {
    padding: 8px 0;
    gap: 8px;
    border-top: 2px solid var(--line);
  }
</style>
