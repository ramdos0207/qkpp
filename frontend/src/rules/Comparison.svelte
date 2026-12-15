<script lang="ts">
  import Actor from './Actor.svelte'
  import PastPlays from './PastPlays.svelte'
  import Trace from './Trace.svelte'
  import type { PartStep } from './compiler'
  import { Copy, Trash2, Play } from 'lucide-svelte'
  import { cached, me, remember, toast } from '../app'
  import { validateDraft, isClassic, isRaw, systemRules, type Settings } from './types'
  import {
    scenarios,
    scenario,
    compare,
    describeResult,
    meets,
    wants,
    type Result,
    type Scenario,
    type Suite,
  } from './samples'

  export let settings: Settings
  export let suite: Suite
  export let current: Scenario | undefined = undefined
  export let tryPosition: (row: Scenario, players: number) => void

  export let editRule: ((step: PartStep, row: Scenario, players: number) => void) | undefined =
    undefined
  export let editable: (step: PartStep) => boolean = () => false
  let opened = false
  let lab: HTMLDetailsElement
  let busy = false
  let error = ''
  let sure = false
  let saved: Suite[] = []
  let at = ''
  let rows: Result[][] = []
  let showOnlyChanged = false
  let title: HTMLElement
  $: storage = 'rules.cases.v1.' + $me.id
  $: saved = cached<Suite[]>(storage, [])
  $: exists = saved.some((entry) => entry.name === suite.name.trim())
  $: labels = [
    '公式',
    '基本設定を反映',
    ...settings.modules.map(
      (m, i) =>
        i +
        1 +
        '　' +
        m.name +
        (m.replaces ? '（' + systemRules[m.replaces].name + 'を差し替え）' : ''),
    ),
  ]
  $: fingerprint = JSON.stringify([
    settings,
    suite.players,
    suite.scenarios.map(({ expect, ...row }) => row),
  ])
  $: fresh = at === fingerprint && rows.length > 0
  $: pending = suite.scenarios.filter((r) => r.expect).length
  $: passed = fresh
    ? rows.filter(
        (row, i) => suite.scenarios[i].expect && meets(row.at(-1)!, suite.scenarios[i].expect),
      ).length
    : 0
  $: changed = fresh ? rows.filter(different).length : 0
  $: issues = fresh ? rows.filter((row) => row.at(-1)!.error).length : 0

  export function reveal() {
    opened = true
    lab?.scrollIntoView({ block: 'start' })
  }

  function different(row: Result[]) {
    const a = row[0],
      b = row.at(-1)!
    return (
      describeResult(a) !== describeResult(b) ||
      a.value !== b.value ||
      a.reason !== b.reason ||
      a.error !== b.error
    )
  }
  function load(item: Suite) {
    suite = structuredClone(item)
    error = ''
    sure = false
  }
  function append(list: Scenario[], replace = false) {
    const next = replace ? [] : suite.scenarios
    if (next.length + list.length > 12) {
      error = '試せる局面は12件までです。不要な局面を削除してください。'
      return
    }
    suite.scenarios = [...next, ...structuredClone(list)]
    error = ''
  }
  function save(remove = false) {
    const name = suite.name.trim()
    if (!name) return
    let next = cached<Suite[]>(storage, []).filter((s) => s.name !== name)
    if (!remove) next = [{ ...suite, name }, ...next]
    if (next.length > 20) {
      error = 'この端末に保存できるのは20組までです。不要なものを削除してください。'
      return
    }
    if (!remember(storage, next)) {
      error = '端末に保存できません。ブラウザの保存容量や設定を確認してください。'
      return
    }
    saved = cached<Suite[]>(storage, [])
    error = ''
    sure = false
    toast(remove ? '保存した組を削除しました。' : 'この端末に試験用の局面を保存しました。')
  }
  function pin() {
    suite.scenarios = suite.scenarios.map((s, i) => ({
      ...s,
      expect: '=' + describeResult(rows[i].at(-1)!),
    }))
    toast('表示中の判定と効果を期待する結果に設定しました。')
  }
  async function run() {
    if (busy) return
    error = validateDraft(settings)
    if (error) return
    busy = true
    const key = fingerprint
    try {
      rows = await compare(settings, suite)
      at = key
      showOnlyChanged = false
      if (at === fingerprint) title?.scrollIntoView({ block: 'start' })
    } catch (e) {
      rows = []
      error = (e as Error).message
    } finally {
      busy = false
    }
  }
</script>

<details bind:this={lab} bind:open={opened} class="lab">
  <summary>局面を並べて判定　<span class="muted num">{suite.scenarios.length}件</span></summary>
  <div class="stack inside">
    <p class="muted">
      公式、基本設定、名前付きルールを上から順に足した場合の判定を比較できます。試験用の局面は対局履歴や統計に残りません。
    </p>
    <div class="form-grid">
      <label class="field">
        人数
        <select bind:value={suite.players}>
          {#each Array(15) as _, i}<option value={i + 2}>{i + 2}人</option>{/each}
        </select>
      </label>
      {#if saved.length}
        <label class="field">
          端末から読み込む
          <select
            on:change={(e) => {
              load(saved[Number(e.currentTarget.value)])
              e.currentTarget.value = ''
            }}
          >
            <option value="" selected disabled>保存した局面の組を選ぶ</option>
            {#each saved as item, i}<option value={i}>
                {item.name}（{item.scenarios.length}件）
              </option>{/each}
          </select>
        </label>
      {/if}
      <label class="field">
        例から入れ替える
        <select
          on:change={(e) => {
            append(scenarios[Number(e.currentTarget.value)].rows, true)
            e.currentTarget.value = ''
          }}
        >
          <option value="" selected disabled>例を選ぶ</option>
          {#each scenarios as item, i}<option value={i}>{item.label}</option>{/each}
        </select>
      </label>
    </div>
    <details class="guide">
      <summary>札と式の入力例</summary>
      <ul>
        <li>札は左から順に入力します。<code>QK</code> は1213、<code>A729</code> は1729です。</li>
        <li>
          スートは <code>7h8h9h</code> のように、s・h・d・c または♠・♥・♦・♣で指定します。省略するとスペードです。
        </li>
        <li>
          式は <code>6=2*3</code> や <code>32=2^5</code>、Xの宣言は <code>X7|X=5</code> と入力します。場の札は式の左辺だけです。
        </li>
        <li>
          席1が手番、場は席2が出したものとして扱います。手札の枚数は指定がなければ配札と出す枚数の大きい方を使います。
        </li>
      </ul>
    </details>
    <div class="samples">
      {#each suite.scenarios as row, i}
        <div class="entry">
          <div class="line">
            <b class="num">{i + 1}</b>
            <label class="field">
              出す札・式<input
                class="number"
                maxlength="128"
                placeholder="QK"
                spellcheck="false"
                bind:value={row.play}
              />
            </label>
            <label class="field">
              場<input
                class="number"
                maxlength="128"
                placeholder="空の場"
                spellcheck="false"
                bind:value={row.field}
              />
            </label>
            <label class="field">
              期待する結果<select bind:value={row.expect}>
                <option value="">指定しない</option>
                {#each wants as [key, name]}<option value={key}>{name}</option>{/each}
                {#if row.expect.startsWith('=')}<option value={row.expect}>
                    {row.expect.slice(1)} と一致
                  </option>{/if}
              </select>
            </label>
            <button
              class="icon"
              disabled={suite.scenarios.length >= 12}
              aria-label={i + 1 + '行目を複製'}
              on:click={() => append([row])}
            >
              <Copy size={16} />
            </button>
            <button
              class="icon"
              disabled={suite.scenarios.length === 1}
              aria-label={i + 1 + '行目を削除'}
              on:click={() => (suite.scenarios = suite.scenarios.filter((_, j) => j !== i))}
            >
              <Trash2 size={16} />
            </button>
          </div>
          <details>
            <summary class="extras">
              局面の詳細
              <span class="muted">
                {[
                  row.turn ? '手番は席' + (row.turn + 1) : '',
                  row.history?.length ? '履歴' + row.history.length + '手' : '',
                  row.revolution ? '革命中' : '',
                  row.drew ? 'ドロー済み' : '',
                  row.all ? '全出し' : row.hand ? '手札' + row.hand + '枚' : '',
                  row.remaining !== 32 ? '山札' + row.remaining + '枚' : '',
                ]
                  .filter(Boolean)
                  .join('・')}
              </span>
            </summary>
            <div class="row">
              <label class="check">
                <input type="checkbox" bind:checked={row.revolution} />革命中
              </label>
              <label class="check">
                <input type="checkbox" bind:checked={row.drew} />ドロー済み
              </label>
              <label class="check"><input type="checkbox" bind:checked={row.all} />全出し</label>
            </div>
            <div class="form-grid">
              <label class="field">
                手札の枚数<input
                  type="number"
                  min="1"
                  max="128"
                  disabled={row.all}
                  placeholder="自動"
                  bind:value={row.hand}
                />
              </label>
              <label class="field">
                山札の残り枚数<input type="number" min="0" max="1024" bind:value={row.remaining} />
              </label>
            </div>
            <Actor bind:row={suite.scenarios[i]} players={suite.players} field={row.field} />
            <PastPlays players={suite.players} bind:history={row.history} />
          </details>
        </div>
      {/each}
    </div>
    <div class="row">
      <button disabled={suite.scenarios.length >= 12} on:click={() => append([scenario()])}>
        局面を追加
      </button>
      {#if current}
        <button
          disabled={suite.scenarios.length >= 12}
          on:click={() => current && append([current])}
        >
          試した札を追加
        </button>
      {/if}
    </div>
    <div class="spread" bind:this={title}>
      <button class="primary" on:click={run} disabled={busy}>
        <Play size={16} />{busy ? '判定中…' : suite.scenarios.length + '件を判定'}
      </button>
      {#if rows.length && !fresh && !busy}<small class="muted">
          条件が変わりました。再判定してください。
        </small>{/if}
    </div>
    {#if fresh}
      <div class="spread">
        <strong class="num" role="status">
          公式との差 {changed}件{#if pending}　期待通り {passed} / {pending}件{/if}
        </strong>
        <label class="check">
          <input type="checkbox" bind:checked={showOnlyChanged} />公式との違いだけ
        </label>
      </div>
      {#if issues}<p class="error">
          判定できない局面が{issues}件あります。結果を開いて入力を確認してください。
        </p>{/if}
      <div class="results">
        <div class="comparison head"><span>手</span><span>公式</span><span>組み合わせ後</span></div>
        {#each rows as result, i}
          {@const row = suite.scenarios[i]}
          {@const after = result.at(-1)!}
          {@const ok = meets(after, row.expect)}
          {#if !showOnlyChanged || different(result)}
            <details>
              <summary>
                <span class="comparison">
                  <span class="num">
                    {i + 1}　{row.play}
                    {#if row.field}<small>場　{row.field}</small>{/if}
                  </span>
                  <span>{describeResult(result[0])}</span>
                  <span
                    class:accent={different(result) && ok && !after.error}
                    class:error={!ok || !!after.error}
                  >
                    {describeResult(after)}
                    {#if row.expect}<small>{ok ? '期待通り' : '期待と違う'}</small>{/if}
                  </span>
                </span>
              </summary>
              <div class="trace">
                {#each result as step, j}
                  <div>
                    <span>{labels[j]}</span>
                    <strong class="num">
                      {describeResult(step)}
                      {#if step.value && step.value !== 'X' && !isClassic(settings) && !isRaw(settings)}（{step.value}）{/if}
                    </strong>
                    {#if step.error || step.reason}<small class:error={!!step.error}>
                        {step.error || step.reason}
                      </small>{/if}
                  </div>
                {/each}
                {#if !after.error && after.trace}
                  <Trace
                    steps={after.trace}
                    modules={settings.modules}
                    {editable}
                    edit={editRule ? (step) => editRule?.(step, row, suite.players) : undefined}
                  />
                {/if}
                {#if !after.error}
                  <button on:click={() => tryPosition(row, suite.players)}>この手で試し対局</button>
                {/if}
              </div>
            </details>
          {/if}
        {/each}
      </div>
      <div class="row">
        <button disabled={!!issues} on:click={pin}>今の判定を期待値にする</button>
        <small class="muted">行を開くと、ルールを1つずつ足した結果が見えます。</small>
      </div>
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <div class="save">
      <label class="field">
        局面の組の名前<input
          maxlength="40"
          bind:value={suite.name}
          on:input={() => (sure = false)}
        />
      </label>
      <button disabled={!suite.name.trim()} on:click={() => save()}>
        {exists ? '局面を更新' : '端末に保存'}
      </button>
      {#if exists}
        {#if sure}
          <button class="danger" on:click={() => save(true)}>削除を確定</button>
          <button on:click={() => (sure = false)}>キャンセル</button>
        {:else}
          <button on:click={() => (sure = true)}>削除</button>
        {/if}
      {/if}
    </div>
    <small class="muted">局面と期待する結果を保存します。別のプリセットにも読み込めます。</small>
  </div>
</details>

<style>
  .lab {
    border-block: 2px solid var(--line);
    padding: 16px 0;
    scroll-margin-top: 16px;
    min-width: 0;
  }
  .inside {
    padding-top: 16px;
  }
  .muted {
    font-size: var(--sm);
    font-weight: 400;
  }
  .samples,
  .results,
  .guide {
    font-size: var(--sm);
    min-width: 0;
  }
  .guide ul {
    padding: 8px 0 0 24px;
  }
  .entry {
    display: grid;
    gap: 8px;
    padding: 12px 0;
    border-bottom: 2px solid var(--line);
  }
  .line {
    display: grid;
    grid-template-columns: 20px minmax(0, 1.1fr) minmax(0, 1fr) minmax(0, 1.2fr) 44px 44px;
    gap: 8px;
    align-items: end;
  }
  .line b {
    line-height: 44px;
  }
  .line input,
  .line select {
    padding-inline: 8px;
  }
  .extras {
    font-size: var(--sm);
    padding-left: 28px;
  }
  .extras span {
    margin-inline-start: 8px;
  }
  .comparison {
    display: grid;
    grid-template-columns: 1.1fr 1fr 1fr;
    gap: 8px;
    align-items: start;
  }
  .comparison small {
    display: block;
    font-weight: 400;
  }
  .head {
    padding-left: 20px;
    font-weight: 700;
    color: var(--muted);
  }
  .results details {
    border-bottom: 2px solid var(--line);
    padding: 12px 0;
  }
  .results summary .comparison {
    display: inline-grid;
    vertical-align: top;
    width: calc(100% - 20px);
  }
  .trace {
    display: grid;
    gap: 8px;
    background: var(--surface);
    border-radius: var(--radius);
    padding: 12px;
    margin: 8px 0;
  }
  .trace div {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 4px 16px;
  }
  .trace small {
    grid-column: 1/-1;
  }
  .save {
    display: flex;
    gap: 8px;
    align-items: flex-end;
    flex-wrap: wrap;
  }
  .save label {
    flex: 1 1 160px;
  }
  .spread {
    scroll-margin-top: 16px;
  }
  @media (max-width: 767px) {
    .line {
      grid-template-columns: 20px 1fr 44px 44px;
    }
    .line label:nth-child(2) {
      grid-column: 2/3;
    }
    .line label:nth-child(3) {
      grid-column: 3/-1;
    }
    .line label:nth-child(4) {
      grid-column: 2/3;
    }
    .extras {
      padding-left: 0;
    }
  }
</style>
