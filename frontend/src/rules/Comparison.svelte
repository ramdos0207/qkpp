<script lang="ts">
  import { onMount } from 'svelte'
  import Rules from './Rules.svelte'
  import Trial from './Trial.svelte'
  import {
    compare,
    describeResult,
    expectations,
    meets,
    type Result,
    type Scenario,
  } from './samples'
  import { presetLabel, validateDraft, type Settings } from './types'

  export let settings: Settings
  export let seats: number
  export let samples: Scenario[]
  export let edit: (settings: Settings) => void

  let config = structuredClone(settings)
  let trial: Scenario | undefined
  let results: [Result, Result][] = []
  let compared = ''
  let busy = false
  let error = ''
  let adjusting = false
  $: invalid = validateDraft(config)
  $: current = JSON.stringify(config) === compared

  onMount(() => {
    void run()
  })

  async function run() {
    if (busy || validateDraft(config)) return
    busy = true
    error = ''
    const next = structuredClone(config)
    try {
      results = await compare(next, seats, samples)
      compared = JSON.stringify(next)
      adjusting = false
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = false
    }
  }
</script>

{#if trial}
  <Trial
    settings={config}
    name={presetLabel(config)}
    {seats}
    entry={trial}
    backLabel="比較に戻る"
    close={() => (trial = undefined)}
  />
{:else}
  <div class="page stack">
    <div class="spread">
      <h1>ルール比較</h1>
      <button disabled={busy || !!invalid} on:click={() => edit(config)}>ルールを編集</button>
    </div>
    <div class="spread">
      <strong>{presetLabel(config)}　{seats}人</strong>
      <button aria-expanded={adjusting} disabled={busy} on:click={() => (adjusting = !adjusting)}>
        {adjusting ? '調整を閉じる' : 'ルールを調整'}
      </button>
    </div>
    {#if adjusting}
      <fieldset disabled={busy}><Rules bind:config /></fieldset>
    {/if}
    {#if invalid && !adjusting}<p class="error" role="alert">{invalid}</p>{/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <div class="spread">
      <h2>判定結果　{samples.length}件</h2>
      <button class="primary" disabled={busy || !!invalid} on:click={run}>再比較</button>
    </div>
    {#if busy}
      <p role="status">比較しています…</p>
    {:else if !current}
      {#if compared}<p role="status">設定を変更しました。再比較してください。</p>{/if}
    {:else}
      <small>各局面を第1席の手として独立に判定します。期待結果は現在の設定で照合します。</small>
      {#each samples as row, i}
        {@const [original, result] = results[i]}
        <section class="panel stack" aria-label={i + 1 + '件目'}>
          <div class="spread">
            <h3 class="number">{i + 1}.　{row.play}</h3>
            <button on:click={() => (trial = row)}>この手を試す</button>
          </div>
          <small class="number">
            場　{row.field || '空'}　手札{row.hand}枚　山札{row.remaining}枚{row.drew
              ? '　ドロー済み'
              : ''}{row.revolution ? '　革命中' : ''}
          </small>
          <div class="judgments">
            {#each [original, result] as outcome, j}
              <div>
                <small>{j ? '現在の設定' : '公式の設定'}</small>
                <strong class:error={!!outcome.error || (outcome.flags & 255) === 2}>
                  {describeResult(outcome)}
                </strong>
                {#if outcome.error || outcome.reason}<small>
                    {outcome.error || outcome.reason}
                  </small>{/if}
                {#if outcome.trace?.length}
                  <details><summary>onPlay の実行順</summary>{outcome.trace.join(' → ')}</details>
                {/if}
              </div>
            {/each}
          </div>
          <div class="row">
            <label>
              期待結果
              <select bind:value={row.expect}>
                <option value="">指定なし</option>
                {#each Object.entries(expectations) as [value, label]}
                  <option {value}>{label}</option>
                {/each}
              </select>
            </label>
            {#if row.expect}
              {@const ok = meets(result, row.expect)}
              <strong class:error={!ok} role="status">
                {ok ? '期待どおり' : '期待と異なります'}
              </strong>
            {/if}
          </div>
        </section>
      {/each}
    {/if}
  </div>
{/if}

<style>
  fieldset {
    min-width: 0;
    padding: 0;
    margin: 0;
    border: 0;
  }
  section {
    gap: 8px;
  }
  .judgments {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 16px;
    padding-block: 8px;
    border-block: 1px solid var(--line);
  }
  .judgments strong,
  .judgments small {
    display: block;
  }
  @media (max-width: 767px) {
    .judgments {
      grid-template-columns: minmax(0, 1fr);
      gap: 8px;
    }
  }
</style>
