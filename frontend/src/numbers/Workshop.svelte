<script lang="ts">
  import { onDestroy } from 'svelte'
  import { cached, me, remember } from '../app'
  import Card from '../Card.svelte'
  import Played from '../play/Played.svelte'
  import { localTable } from '../play/local'
  import { cardsOnly } from '../play/mode'
  import { openRuleEditor } from '../rules/launch'
  import type { Scenario } from '../rules/samples'
  import { systemRules, type Action, type SystemRule } from '../rules/types'
  import { editPosition } from './api'
  import LearningTable from './LearningTable.svelte'
  import { PositionLab } from './position-lab'
  import { resultLabel, type Checked } from './position-orders'
  import { example } from './position-scenario'
  import {
    cases,
    evaluate,
    exercises,
    goalLabel,
    subtract,
    workshopPosition,
    type Impact,
    type Report,
  } from './workshop'

  const engine = new PositionLab()
  onDestroy(() => engine.close())
  const storage = 'workshop.' + $me.id
  const stored = cached<Record<string, unknown>>(storage, {})
  let complete: Record<string, SystemRule[]> = {}
  for (const item of exercises) {
    const ids = stored[item.id]
    if (Array.isArray(ids) && ids.length && ids.every((id) => item.options.includes(id)))
      complete[item.id] = item.options.filter((id) => ids.includes(id))
  }
  const drafts = { ...complete }
  let index = Math.max(
    0,
    exercises.findIndex((item) => !complete[item.id]),
  )
  let chosen = drafts[exercises[index].id] ?? []
  let showHint = false
  let reports: Report[] = []
  let impact: Impact[] = []
  let room: ReturnType<typeof localTable> | undefined
  let feedback: Checked | undefined
  let initialAction: Action | undefined
  let suite: Scenario[] | undefined
  let busy = false
  let error = ''
  let saved = true
  $: lesson = exercises[index]
  $: setup = workshopPosition(lesson, chosen)
  $: matched = reports.filter((r) => r.matched).length
  $: success = matched === lesson.examples.length
  $: finished = Object.keys(complete).length
  $: next =
    index + 1 < exercises.length ? index + 1 : exercises.findIndex((item) => !complete[item.id])

  function reset(ids: SystemRule[]) {
    chosen = ids
    reports = []
    suite = undefined
    impact = []
    feedback = undefined
    error = ''
  }

  function choose(i: number) {
    if (busy || i < 0 || !exercises[i]) return
    drafts[lesson.id] = chosen
    index = i
    reset(drafts[exercises[i].id] ?? [])
    showHint = false
    window.scrollTo(0, 0)
  }

  function toggle(id: SystemRule) {
    if (!busy)
      reset(
        lesson.options.filter((rule) =>
          rule === id ? !chosen.includes(id) : chosen.includes(rule),
        ),
      )
  }

  async function run(fn: () => Promise<void>) {
    if (busy) return
    busy = true
    error = ''
    try {
      await fn()
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = false
    }
  }

  function judge() {
    return run(async () => {
      const outcome = await evaluate(engine, lesson, chosen)
      reports = outcome.reports
      if (reports.every((r) => r.matched)) {
        suite = cases(outcome.view, lesson)
        complete = { ...complete, [lesson.id]: chosen }
        saved = remember(storage, complete)
      }
    })
  }

  function compare() {
    return run(async () => {
      impact = await subtract(engine, lesson, chosen)
    })
  }

  function trial(action?: Action) {
    return run(async () => {
      const { view } = await engine.start(setup)
      room = localTable(view, setup.settings, ['あなた', '相手'], lesson.title)
      initialAction = action
      feedback = undefined
      window.scrollTo(0, 0)
    })
  }

  function act(action: Action) {
    return run(async () => {
      feedback = undefined
      feedback = await engine.probe(0, action)
    })
  }

  function back() {
    room = undefined
    error = ''
    window.scrollTo(0, 0)
  }

  function edit(action?: Action) {
    const sample = action && room ? example(room.view, { seat: 0, action }) : suite
    openRuleEditor(setup.settings, 'edit', lesson.title, 2, sample)
  }
</script>

{#if room}
  <div class="spread">
    <h2>{lesson.title}</h2>
    <button on:click={back} disabled={busy}>組み合わせに戻る</button>
  </div>
  <LearningTable
    {room}
    {busy}
    {act}
    {initialAction}
    exercise={{ pass: false, draw: false, feedback: true, offline: true }}
    quiz={{
      title: 'ルールを試す',
      cards: setup.field?.cards || [],
      text: room.view.field
        ? cardsOnly(setup.settings)
          ? '場の札　' + room.view.field.cards.length + '枚'
          : room.view.field.value
        : '場は空です',
    }}
    subtitle="1手ずつ判定し、元の場と手札に戻します"
  >
    <div role="status">
      {#if feedback}
        <div class="panel stack">
          <div class="row">
            <div>
              <Played action={feedback.action} classic={cardsOnly(setup.settings)} base={10} />
            </div>
            <strong class:error={feedback.rejected || feedback.move?.penalty}>
              {resultLabel(feedback, false)}
            </strong>
          </div>
          {#if feedback.rejected}<p>{feedback.rejected}</p>{/if}
          <div>
            <button on:click={() => edit(feedback?.action)} disabled={busy}>
              この手でルールを比較
            </button>
          </div>
        </div>
      {/if}
      {#if error}<p class="error">{error}</p>{/if}
    </div>
    <div class="stack" slot="side">
      <h3>選んだルール</h3>
      {#each chosen as id}
        <strong>{systemRules[id].name}</strong>
      {:else}
        <p>空のゲーム</p>
      {/each}
      <p>{lesson.aim}</p>
      <button on:click={() => editPosition(setup)} disabled={busy}>局面を編集する</button>
    </div>
  </LearningTable>
{:else}
  <div class="spread">
    <h2>ルールを組む練習</h2>
    <div class="row">
      <a href="#/learn/tutorial">遊び方へ</a>
      <strong class="num">達成　{finished} / {exercises.length}</strong>
    </div>
  </div>
  <div class="intro">
    <label class="field">
      課題
      <select
        disabled={busy}
        value={index}
        on:change={(e) => choose(Number(e.currentTarget.value))}
      >
        {#each exercises as item, i}
          <option value={i}>{i + 1}. {item.title}{complete[item.id] ? '　済' : ''}</option>
        {/each}
      </select>
    </label>
    <p>{lesson.aim}</p>
  </div>
  <div class="columns">
    <section class="stack">
      <div class="row">
        <h3>場</h3>
        {#each setup.field?.cards || [] as card}
          <Card {card} size={36} />
        {:else}
          <span>空</span>
        {/each}
      </div>
      <small>
        例の番号を選ぶと、卓でその手を試せます。{#if lesson.id === 'factor'}式を試すには「合成数出し」を選びます。{/if}
      </small>
      <table>
        <thead>
          <tr><th>例</th><th>出す手</th><th>目標</th></tr>
        </thead>
        <tbody>
          {#each lesson.examples as sample, i}
            {@const report = reports[i]}
            <tr>
              <th scope="row">
                <button
                  class="link"
                  aria-label={'例' + (i + 1) + 'を卓で試す'}
                  disabled={busy ||
                    (!!sample.action.factors?.length && !chosen.includes('factors'))}
                  on:click={() => trial(sample.action)}
                >
                  {i + 1}
                </button>
              </th>
              <td><Played action={sample.action} classic base={10} size={32} /></td>
              <td>
                <strong>{goalLabel(sample.goal)}</strong>
                {#if report}
                  <div class:accent={report.matched} class:error={!report.matched}>
                    {report.matched ? '一致' : '実際は' + resultLabel(report.actual, false)}
                  </div>
                {/if}
              </td>
            </tr>
            {#if report && !report.matched && report.actual.rejected}
              <tr><td colspan="3" class="why">{report.actual.rejected}</td></tr>
            {/if}
          {/each}
        </tbody>
      </table>
      <small>
        各例は同じ場から始めます。「出せない」は手を選び直せます。「誤宣言」は手番を消費します。
      </small>
    </section>
    <div class="panel stack">
      <div class="spread">
        <h3>空のゲームにルールを足す</h3>
        <button class="link" on:click={() => reset([])} disabled={busy || !chosen.length}>
          すべて外す
        </button>
      </div>
      <p>すべての例が目標どおりになるように選びましょう。</p>
      <div>
        {#each lesson.options as id}
          <label class="check" class:selected={chosen.includes(id)}>
            <input
              type="checkbox"
              checked={chosen.includes(id)}
              disabled={busy}
              on:change={() => toggle(id)}
            />
            <span>
              <strong>{systemRules[id].name}</strong>
              <small>
                {systemRules[id].description}
                {#if id === 'numberKind'}ここでは素数を指定します。{/if}
              </small>
            </span>
          </label>
        {/each}
      </div>
      <div class="row">
        {#if success && next >= 0}
          <button class="primary" on:click={() => choose(next)} disabled={busy}>次の課題</button>
        {:else if !success}
          <button class="primary" on:click={judge} disabled={busy}>判定を確かめる</button>
        {/if}
        <button on:click={() => trial()} disabled={busy}>卓で手を試す</button>
        <button class="link" on:click={() => (showHint = !showHint)} aria-expanded={showHint}>
          {showHint ? 'ヒントを閉じる' : 'ヒント'}
        </button>
      </div>
      {#if showHint}<p>{lesson.hint}</p>{/if}
      <div role="status">
        {#if error}<p class="error">{error}</p>
        {:else if busy}<p>判定中です。</p>
        {:else if success}
          <strong class="accent">
            すべて一致しました。{finished === exercises.length ? '全課題を達成しました。' : ''}
          </strong>
        {:else if reports.length}
          <p>
            {reports.length}例中{matched}例が一致しました。例{reports
              .flatMap((r, i) => (r.matched ? [] : [i + 1]))
              .join('・')}を見直しましょう。
          </p>
        {/if}
        {#if !saved}<p class="error">
            この端末に記録できませんでした。空き容量を確認してください。
          </p>{/if}
      </div>
      {#if success}
        {#if impact.length}
          <h3>1つずつ外したときの変化</h3>
          {#each impact as item}
            <div>
              <strong>{systemRules[item.id].name}</strong>
              <p>
                {item.changed.length
                  ? '例' + item.changed.join('・') + 'が目標から外れます。'
                  : '今回の例はすべて一致します。'}
              </p>
            </div>
          {/each}
        {:else}
          <button on:click={compare} disabled={busy}>1つずつ外して比べる</button>
        {/if}
      {:else if complete[lesson.id] && complete[lesson.id] !== chosen}
        <div>
          <button class="link" on:click={() => reset(complete[lesson.id])} disabled={busy}>
            達成時の組み合わせに戻す
          </button>
        </div>
      {/if}
    </div>
  </div>
  <div class="row">
    <button on:click={() => edit()} disabled={busy}>
      {suite ? '例と目標をルールの比較へ' : '選んだ設定でルールを作る'}
    </button>
    <button on:click={() => editPosition(setup)} disabled={busy}>局面を編集する</button>
  </div>
  <small>達成した組み合わせは、この端末だけに記録します。</small>
  <div class="row">
    <strong>自由に組み合わせる</strong>
    <a href="#/rules/compose/empty">空のゲーム</a>
    <a href="#/rules/compose/standard">素数大富豪</a>
    <a href="#/rules/compose/classic">普通の大富豪</a>
  </div>
{/if}

<style>
  .intro,
  .columns {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 24px;
    align-items: start;
  }
  .intro {
    grid-template-columns: minmax(244px, 35%) minmax(0, 1fr);
    align-items: end;
  }
  .check {
    padding: 8px;
    border-radius: var(--radius);
  }
  .selected {
    background: var(--bg);
  }
  .check small {
    display: block;
  }
  td,
  th {
    font-size: var(--sm);
    padding: 4px;
  }
  .why {
    padding: 8px 4px;
  }
  th .link {
    min-width: 36px;
  }
  @media (max-width: 767px) {
    .intro,
    .columns {
      grid-template-columns: minmax(0, 1fr);
      gap: 12px;
    }
  }
</style>
