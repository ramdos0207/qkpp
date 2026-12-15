<script lang="ts">
  import { proposalChanges } from '../play/setup'
  import { isClassic, type Settings } from './types'
  import { compare, describeResult, scenario, scenarios, type Result, type Suite } from './samples'
  export let before: Settings
  export let after: Settings
  export let oldLabel = '前'
  export let newLabel = '後'
  export let suite: Suite | undefined = undefined
  let play = isClassic(after) ? '8h' : '57'
  let field = ''
  let flip = false
  let group = -1
  let busy = false
  let issue = ''
  let rows: { title: string; first: string; next: string }[] = []
  $: diff = proposalChanges(before, after)
  $: tests =
    group === -1
      ? { name: '', players: 2, scenarios: [{ ...scenario(play, field), revolution: flip }] }
      : group === -2 && suite
        ? suite
        : { name: '', players: 2, scenarios: scenarios[group]?.rows ?? [] }
  $: serialized = JSON.stringify([tests, before, after])
  let done = ''
  function verdict(row: Result[]) {
    const result = row.at(-1)!
    return result.error || describeResult(result) + (result.reason ? '　' + result.reason : '')
  }
  async function run() {
    if (busy) return
    busy = true
    issue = ''
    done = ''
    const state = serialized
    const input = structuredClone(tests)
    const next = structuredClone(after)
    try {
      const a = await compare(before, input)
      const b = await compare(next, input)
      rows = input.scenarios.map((r, i) => ({
        title: r.play + (r.field ? '　場 ' + r.field : '') + (r.revolution ? '　革命' : ''),
        first: verdict(a[i]),
        next: verdict(b[i]),
      }))
      done = state
    } catch (e) {
      if (state === serialized) issue = (e as Error).message
    } finally {
      busy = false
    }
  }
</script>

<section class="stack">
  <div class="stack changes">
    <h3>{oldLabel} → {newLabel}</h3>
    {#each diff as line}
      <p>{line}</p>
    {:else}
      <p class="muted">構成と設定に変更はありません。</p>
    {/each}
  </div>
  <div class="stack compare">
    <div class="spread">
      <label class="field">
        判定を比べる
        <select bind:value={group} disabled={busy}>
          <option value={-1}>自分で入力</option>
          {#if suite?.scenarios.length}<option value={-2}>編集中の比較用の局面</option>{/if}
          {#each scenarios as s, i}<option value={i}>{s.label}</option>{/each}
        </select>
      </label>
      <button
        on:click={run}
        disabled={busy || !tests.scenarios.length || (group === -1 && !play.trim())}
      >
        {busy ? '判定中…' : '同じ手を両方で判定'}
      </button>
    </div>
    {#if group === -1}
      <div class="row">
        <label class="field">
          出す札<input maxlength="128" placeholder="例　6=2*3" bind:value={play} disabled={busy} />
        </label>
        <label class="field">
          場の札<input maxlength="128" placeholder="空の場" bind:value={field} disabled={busy} />
        </label>
        <label class="check">
          <input type="checkbox" bind:checked={flip} disabled={busy} />革命中
        </label>
      </div>
    {/if}
    {#if issue}<p class="error" role="alert">{issue}</p>{/if}
    {#if serialized === done}
      <div role="status" class="stack changes">
        <b>
          {rows.length}件中{rows.filter((r) => r.first !== r.next)
            .length}件で判定・説明が変わりました。
        </b>
        {#each rows as row}
          <div class="case">
            <strong class="num scroll">{row.title}</strong>
            <span>{oldLabel}　{row.first}</span>
            <span class:accent={row.first !== row.next}>{newLabel}　{row.next}</span>
          </div>
        {/each}
      </div>
    {/if}
    <small class="muted">
      出すときの判定を比べます。先手や手番の進め方は試し対局で確認できます。
    </small>
  </div>
</section>

<style>
  section {
    font-size: var(--sm);
  }
  .changes {
    gap: 4px;
  }
  .compare {
    border-top: 2px solid var(--line);
    padding-top: 12px;
    gap: 8px;
  }
  .row .field {
    flex: 1 1 112px;
  }
  .case {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    border-left: 4px solid var(--line);
    padding-left: 8px;
    margin-top: 4px;
  }
</style>
