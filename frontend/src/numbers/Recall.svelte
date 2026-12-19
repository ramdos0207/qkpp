<script lang="ts">
  import { features } from '../features'
  import { tick } from 'svelte'
  import { cached, go, me, online, prefs, remember, route, sound } from '../app'
  import { soloRoom } from './lesson'
  import type { Action } from '../rules/types'
  import { mark } from './api'
  import LearningTable from './LearningTable.svelte'
  import RecallAnswer from './RecallAnswer.svelte'
  import { digits, formula } from './notation'
  import { examples, judge, selectRound, type RecordOfStudy, type Result } from './recall'
  import { topics, questions, type Course, type Question } from './recall-cards'

  const picked = $route[2] || 'pair'
  const course: Course =
    picked === 'mix' || Object.hasOwn(topics, picked) ? (picked as Course) : 'pair'
  const storage = 'recall.' + ($me.id || 'guest')
  const saved = cached<RecordOfStudy>(storage, {})
  let memory: RecordOfStudy = saved && typeof saved === 'object' ? saved : {}
  const repeat = $route[3] === 'review' && selectRound(course, memory, true)
  let session = repeat && repeat.length ? repeat : selectRound(course, memory)
  let results: Result[] = []
  let task: Question | undefined
  let options: string[] = []
  let answer: Result | undefined
  let busy = false
  let showHint = false
  let usedHint = false
  let misses = 0
  let feedback = ''
  let error = ''
  let storageFull = false
  let heading: HTMLElement
  let nextButton: HTMLButtonElement
  let review = !!(repeat && repeat.length)
  $: correct = results.filter((r) => r.first).length
  $: missed = results.filter((r) => !r.first).map((r) => r.task)
  $: pool = questions.filter((q) => course === 'mix' || q.topic === course)
  $: difficult = selectRound(course, memory, true)
  $: progress = pool.filter((q) => memory[q.id]?.first === true).length

  async function open(q?: Question, focus = false) {
    error = feedback = ''
    showHint = usedHint = false
    misses = 0
    answer = undefined
    options = []
    task = q
    if (focus) {
      await tick()
      heading?.focus({ preventScroll: true })
      heading?.scrollIntoView({ block: 'nearest' })
    }
    if (!q) return
    busy = true
    try {
      options = await examples(q)
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = false
    }
  }
  function start(list: Question[], retry: boolean) {
    if (busy || !list.length) return
    session = list
    results = []
    review = retry
    void open(session[0], true)
  }
  function hint() {
    usedHint = true
    showHint = !showHint
  }
  async function finish(submitted?: string) {
    if (!task || answer) return
    const first = !!submitted && !usedHint && !misses
    answer = { task, submitted, first, misses, hint: usedHint }
    results = [...results, answer]
    memory[task.id] = { at: Date.now(), first }
    storageFull = !remember(storage, memory)
    if (submitted) sound('win')
    await tick()
    nextButton?.focus({ preventScroll: true })
    heading?.scrollIntoView({ block: 'nearest' })
  }
  async function play(action: Action) {
    if (!task || busy || answer) return
    error = feedback = ''
    busy = true
    try {
      const result = await judge(task, action)
      if (!result.valid) {
        feedback = result.message
        misses++
        sound('error')
      } else {
        mark(result.number, 'learn')
        await finish(result.text)
      }
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = false
    }
  }
  void open(session[0])
</script>

<div class="stack">
  <div class="spread">
    <h2>手札から出す練習</h2>
    <label class="row">
      練習の種類
      <select
        value={course}
        disabled={busy}
        on:change={(e) => go('/learn/recall/' + e.currentTarget.value)}
      >
        {#each Object.entries(topics) as [key, text]}
          <option value={key}>{text}</option>
        {/each}
        <option value="mix">5種類を1問ずつ</option>
      </select>
    </label>
  </div>
  <section class="stack">
    <div class="spread">
      <h3 bind:this={heading} tabindex="-1">
        {#if task}
          {review ? '復習　' : ''}第{results.length + (answer ? 0 : 1)}問　{task.field
            .length}枚で返す
        {:else}
          {session.length}問の結果
        {/if}
      </h3>
      <strong class="num">自力正解 {correct} / {session.length}</strong>
    </div>
    {#if task}
      <p>
        {#if task.topic === 'reverse'}革命中です。場より小さい数を出してください。
        {:else if task.topic === 'factors'}場より大きい数を出してください。式は左辺の枚数で比べます。
        {:else if task.topic === 'pair'}場より大きい数を出してください。
        {:else}場より大きい素数を出してください。{/if}
      </p>
      {#key task.id}
        <LearningTable
          room={soloRoom(task.hand, task.field, {
            factors: task.topic === 'factors',
            revolution: task.topic === 'reverse',
          })}
          act={play}
          busy={busy || !options.length}
          done={!!answer || !options.length}
          exercise={{ pass: false, draw: false, feedback: true, offline: true }}
          quiz={{
            title:
              (task.topic === 'reverse' ? '革命中　' : '') + '場の札　' + task.field.length + '枚',
            cards: Array.from(task.field),
            text: digits(task.field),
          }}
          subtitle={topics[task.topic]}
        >
          {#if answer}
            <div class="spread">
              <div role="status">
                {#if answer.submitted}
                  <h3 class="accent">正解です。</h3>
                  <p class="number">
                    {formula(digits(answer.submitted))}
                    {#if answer.misses}　{answer.misses + 1}回目{/if}
                    {#if answer.hint}　ヒント使用{/if}
                  </p>
                {:else}<h3>解答例を確認しましょう。</h3>{/if}
              </div>
              <button
                class="primary"
                bind:this={nextButton}
                on:click={() => open(session[results.length], true)}
              >
                {results.length === session.length ? '結果を見る' : '次の問題'}
              </button>
            </div>
            <RecallAnswer result={answer} {options} />
          {:else if options.length}
            {#if feedback}<p class="error" role="status">{feedback}</p>{/if}
            <div class="spread">
              <button class="link" disabled={busy} on:click={hint}>
                {showHint ? 'ヒントを閉じる' : 'ヒントを見る'}
              </button>
              <button disabled={busy} on:click={() => finish()}>答えを見る</button>
            </div>
            {#if showHint}
              <p role="status">
                {$prefs.notation === 'numbers' ? task.hint.replace(/[ATJQK]/g, digits) : task.hint}
              </p>
            {/if}
          {:else if busy}<p role="status">手札を用意しています。</p>{/if}
          {#if error}
            <p class="error" role="alert">{error}</p>
            {#if !options.length}
              <div><button disabled={busy} on:click={() => open(task)}>読み込み直す</button></div>
            {/if}
          {/if}
          <div slot="side" class="stack">
            <h3>この端末の記録</h3>
            <div>
              <div class="spread">
                <span>自力で返せた問題</span><b class="num">{progress} / {pool.length}</b>
              </div>
              <progress value={progress} max={pool.length} aria-label="この端末で自力正解"
              ></progress>
            </div>
            <small>ヒントを使わず1回で出せると自力正解です。各問題の直近の結果を数えます。</small>
            {#if difficult.length}
              <div>
                <button disabled={busy} on:click={() => start(difficult, true)}>
                  苦手な問題を復習（{difficult.length}問）
                </button>
              </div>
            {/if}
            {#if storageFull}<p class="error" role="alert">
                端末に保存できません。保存領域を確認してください。
              </p>{/if}
            {#if features.stats}<small class="muted">
                {$online
                  ? '正解した数だけ図鑑に「学習」で記録します。'
                  : 'オフラインのため図鑑には記録されません。'}
              </small>{/if}
            <hr />
            <div class="row">
              <a href="#/learn/drill">暗記練習</a><a href="#/learn/puzzles">詰め問題</a>
            </div>
          </div>
        </LearningTable>
      {/key}
    {:else}
      <div class="stack">
        <progress aria-label="自力正解" value={correct} max={session.length}></progress>
        <table>
          <thead><tr><th>場</th><th>あなたの手</th><th>結果</th></tr></thead>
          <tbody>
            {#each results as entry}
              <tr>
                <td class="number">
                  {digits(entry.task.field)}{entry.task.topic === 'reverse' ? '（革命）' : ''}
                </td>
                <td class="number">{entry.submitted ? formula(digits(entry.submitted)) : '—'}</td>
                <td class:accent={entry.first}>
                  {entry.first
                    ? '自力正解'
                    : !entry.submitted
                      ? '解答を表示'
                      : entry.hint
                        ? 'ヒント使用'
                        : '再挑戦で正解'}
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
        <div class="row">
          {#if missed.length}
            <button class="primary" on:click={() => start(missed, true)}>
              この{missed.length}問を復習
            </button>
          {/if}
          <button
            class:primary={!missed.length}
            on:click={() => start(selectRound(course, memory), false)}
          >
            次の5問
          </button>
        </div>
        <p>
          {missed.length
            ? 'ヒントや解答を見た手と、間違えた手をもう一度試せます。'
            : '全問を自力で返せました。別の種類にも挑戦しましょう。'}
        </p>
      </div>
    {/if}
  </section>
</div>

<style>
  progress {
    width: 100%;
    accent-color: var(--accent);
  }
  select {
    width: auto;
    max-width: 100%;
  }
</style>
