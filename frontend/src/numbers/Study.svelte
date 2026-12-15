<script lang="ts">
  import { call } from '../app'
  import { isClassic, preset } from '../rules/types'
  import Card from '../Card.svelte'
  import Moves from './Moves.svelte'
  import PracticeAdd from './PracticeAdd.svelte'
  import PracticeMove from './PracticeMove.svelte'
  import { practiceMove } from './practice'
  import { inspectStudy } from './api'
  import { digits } from './notation'
  import { moveName, solver, type Analysis, type Attempt, type Study } from './learn'

  export let attempt: Attempt
  export let retry: (index: number) => void
  export let busy: boolean
  export let working = false

  // The parent keys this component by the finished attempt's nonce.
  const record = attempt.nonce
  const cached = new Map<number, Analysis>()
  let steps = attempt.study
  let index: number | undefined
  let analysis: Analysis | undefined
  let error = ''
  let calculating = false
  $: step = steps.find((s) => s.index === index)
  $: longest = steps.reduce((a, b) => (a.ms >= b.ms ? a : b))
  $: classic = isClassic(preset(attempt.puzzle.preset))

  function duration(ms: number) {
    if (ms < 1000) return '1秒未満'
    if (ms < 60000) return Math.floor(ms / 1000) + '秒'
    return Math.floor(ms / 60000) + '分' + Math.floor((ms % 60000) / 1000) + '秒'
  }

  async function compare(i: number) {
    if (working || busy) return
    index = i
    error = ''
    analysis = cached.get(i)
    if (analysis) return
    working = calculating = true
    try {
      const result = await solver('learn.analyze', { record, index: i })
      if (!result.analysis)
        throw new Error('分析結果を取得できません。もう一度手を選んでください。')
      analysis = result.analysis
      cached.set(i, analysis)
    } catch (e) {
      error = (e as Error).message
    } finally {
      working = calculating = false
    }
  }

  async function bookmark(s: Study) {
    working = true
    error = ''
    const marked = !s.marked
    try {
      await call('learn.bookmark', { record, index: s.index, marked })
      steps = steps.map((t) => (t.index === s.index ? { ...t, marked } : t))
    } catch (e) {
      error = (e as Error).message
    } finally {
      working = false
    }
  }

  function verdict(a: Analysis) {
    if (!a.played) {
      if (a.proof.winner === 0) return 'ここからまだ勝てます。'
      if (a.proof.winner === 1) return 'ここからはCPUが勝ちます。前の手を振り返ってみましょう。'
      return 'ここでは双方に必勝手順がありません。'
    }
    if (a.after === 0) return 'この手で勝てます。'
    if (a.proof.winner === 0) {
      return a.after === 1
        ? 'この手で勝ちを逃しました。CPUの応手を確認しましょう。'
        : 'この手で必勝手順がなくなりました。'
    }
    if (a.proof.winner === 1) return 'この手の前からCPUが勝てます。前の手を振り返ってみましょう。'
    return a.after === 1 ? 'この手でCPUが勝てるようになりました。' : '双方に必勝手順がありません。'
  }
  function practiceChoices(a: Analysis, i: number) {
    const values = new Map<string, string>()
    for (const move of [attempt.log[i], ...a.line, ...a.response]) {
      const token = practiceMove(move)
      const value = digits(token)
      if (value.length >= 2 && !values.has(value)) values.set(value, token)
      if (values.size === 6) break
    }
    return Array.from(values.values())
  }

  function inspect(a: Analysis, cursor: number, includeOwn: boolean) {
    if (!attempt.position) return
    const prefix = attempt.log.slice(0, cursor)
    const best = { cursor, log: [...prefix, ...a.line] }
    const own = includeOwn ? [...prefix, attempt.log[cursor], ...a.response] : undefined
    inspectStudy(attempt.position, best, own)
  }
</script>

<section class="stack">
  <div class="spread">
    <h3>自分の手を振り返る</h3>
    <a href="#/learn/review">復習の一覧</a>
  </div>
  <p class="muted">手を選ぶと、その局面での最善手と比べられます。</p>
  <div class="row">
    {#each steps as s}
      <button
        class="step"
        aria-pressed={index === s.index}
        disabled={busy || working}
        on:click={() => compare(s.index)}
      >
        <span class="row">
          <small>{s.index + 1}手目</small>
          {#if s.marked}<small class="accent">復習</small>{/if}
          {#if s.ms}
            <small class="muted">
              {steps.length > 1 && s.index === longest.index ? '最長 ' : ''}{duration(s.ms)}
            </small>
          {/if}
        </span>
        <span class="number">{moveName(attempt.log[s.index], classic)}</span>
      </button>
    {/each}
  </div>
  {#if step}
    {@const actual = attempt.log[step.index]}
    <div class="panel stack">
      <div class="spread">
        <strong class="number">{step.index + 1}手目　{moveName(actual, classic)}</strong>
        <div class="row">
          <button disabled={busy || working} on:click={() => bookmark(step)}>
            {step.marked ? '復習から外す' : '復習に追加'}
          </button>
          <button disabled={busy || working} on:click={() => retry(step.index)}>
            ここから解き直す
          </button>
        </div>
      </div>
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      {#if calculating}<p role="status">最善手と比べています…</p>{/if}
      {#if analysis}
        {@const a = analysis}
        {@const pos = a.position}
        {@const choices = !classic ? practiceChoices(a, step.index) : []}
        {@const same =
          actual && a.line.length && moveName(actual, classic) === moveName(a.line[0], classic)}
        <p role="status"><strong class:accent={a.after === 0}>{verdict(a)}</strong></p>
        <div class="snapshot">
          <div class="row">
            <span>自分</span>
            {#each pos.hands[0] as card}<Card {card} size={36} />{/each}
            {#if a.drew}<small>引いた後</small>{/if}
          </div>
          <div class="row">
            <span>CPU</span>
            {#each pos.hands[1] as card}<Card {card} size={36} />{/each}
          </div>
          <div class="row">
            <span>場</span>
            {#if pos.field}
              {#each pos.field.cards as card}<Card {card} size={36} />{/each}
              {#if !classic}<strong class="num">{pos.field.value}</strong>
              {:else if pos.field.stair}<strong>階段</strong>{/if}
            {:else}空{/if}
            {#if pos.revolution}<strong>革命中</strong>{/if}
          </div>
          <div class="row">
            <span>山札</span>
            {#each pos.deck as card}<Card {card} size={36} />{:else}なし{/each}
          </div>
          {#if a.discard.length}
            <div class="row">
              <span>捨て札</span>
              {#each a.discard as card}<Card {card} size={36} />{/each}
            </div>
          {/if}
        </div>
        <div class="form-grid">
          {#if actual && !same}
            <div class="stack">
              <strong>自分の手から最善を尽くすと</strong>
              <Moves
                label="自分の手の続き"
                moves={[actual, ...a.response]}
                inspect={!classic}
                {classic}
              />
              <PracticeMove
                move={actual}
                settings={pos.settings}
                reverse={pos.revolution}
                title="自分の手で練習"
                add={false}
                newTab
              />
            </div>
          {/if}
          <div class="stack">
            <strong>{same ? '自分の手と最善手が一致しました。' : 'この局面からの最善手順'}</strong>
            <Moves label="最善手順" moves={a.line} inspect={!classic} {classic} />
            <PracticeMove
              move={a.line[0]}
              settings={pos.settings}
              reverse={pos.revolution}
              title="最善手で練習"
              add={false}
              newTab
            />
          </div>
        </div>
        {#if attempt.position && step.index + Math.max(a.line.length, actual && !same ? 1 + a.response.length : 0) <= 512}
          <div class="row">
            <button
              disabled={busy || working}
              on:click={() => inspect(a, step.index, !!actual && !same)}
            >
              この手の前から卓で検討
            </button>
            <small class="muted">最初から手順を再現します。問題レートは変わりません。</small>
          </div>
        {/if}
        {#if choices.length}
          <div class="row">
            <small>暗記リスト</small>
            {#each choices as input (input)}
              <PracticeAdd {input} showNumber />
            {/each}
          </div>
        {/if}
      {/if}
    </div>
  {/if}
</section>

<style>
  .step {
    align-items: start;
    flex-direction: column;
    gap: 4px;
    padding: 8px 12px;
  }
  .step[aria-pressed='true'] {
    border-color: var(--accent);
    background: var(--surface);
  }
  .step .number {
    max-width: 100%;
    font-size: var(--md);
  }
  .snapshot {
    display: grid;
    gap: 8px;
  }
  .snapshot .row > span:first-child {
    min-width: 4em;
    font-size: var(--sm);
    font-weight: 700;
  }
</style>
