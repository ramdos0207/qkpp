<script lang="ts">
  import { onMount, untrack } from 'svelte'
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

  interface Props {
    settings: Settings
    seats: number
    samples: Scenario[]
    edit: (settings: Settings) => void
  }

  let { settings, seats, samples, edit }: Props = $props()

  let config = $state(untrack(() => $state.snapshot(settings)))
  let trial = $state<Scenario>()
  let results: [Result, Result][] = $state([])
  let compared = $state('')
  let busy = $state(false)
  let error = $state('')
  let adjusting = $state(false)
  const invalid = $derived(validateDraft(config))
  const current = $derived(JSON.stringify(config) === compared)

  onMount(() => {
    void run()
  })

  async function run() {
    if (busy || validateDraft(config)) return
    busy = true
    error = ''
    const next = $state.snapshot(config)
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
      <button disabled={busy || !!invalid} onclick={() => edit(config)}>ルールを編集</button>
    </div>
    <div class="spread">
      <strong>{presetLabel(config)}　{seats}人</strong>
      <button aria-expanded={adjusting} disabled={busy} onclick={() => (adjusting = !adjusting)}>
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
      <button class="primary" disabled={busy || !!invalid} onclick={run}>再比較</button>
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
            <button onclick={() => (trial = row)}>この手を試す</button>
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
                  <small class="muted">onPlay: {outcome.trace.join(' → ')}</small>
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
    border-block: 2px solid var(--line);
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
