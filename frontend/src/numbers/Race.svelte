<script lang="ts">
  import { onMount, untrack } from 'svelte'
  import { call, jstDay, me, online, sound } from '../app'
  import {
    type Score,
    type Run,
    elapsed,
    type RaceMode,
    racePenalties,
    raceRules,
    takeRaceStart,
  } from './learn'
  import { raceRoom } from './lesson'
  import type { Action, MoveRecord } from '../rules/types'
  import LearningTable from './LearningTable.svelte'
  import MoveLog from '../play/Score.svelte'

  interface Props {
    mode: RaceMode
  }

  let { mode }: Props = $props()
  const daily = $derived(mode.path === 'daily')
  const autoStart = untrack(() => takeRaceStart(mode.path))
  let run = $state<Run>()
  let moves: MoveRecord[] = $state([])
  const room = $derived(run && raceRoom(run, moves))
  function describe(m: MoveRecord) {
    return m.penalty
      ? '誤宣言・+10秒'
      : m.action.type === 'draw'
        ? 'ドロー・+3秒'
        : m.out
          ? '上がり'
          : ''
  }
  let sync = 0
  let time = $state(0)
  let busy = $state(autoStart)
  let error = $state('')
  let rankingError = $state('')
  let scores: Score[] = $state([])
  let givingUp = $state(false)
  let currentDay = $state($jstDay)
  let notice = $state('')
  let revision = 0
  async function ranking() {
    const request = ++revision
    rankingError = ''
    try {
      const next = await call<Score[]>('learn.scores', { daily })
      if (request === revision) scores = next
    } catch {
      if (request === revision) {
        scores = []
        rankingError = '順位表を読み込めませんでした。時間をおいて画面を更新してください。'
      }
    }
  }
  function rollover(day: number) {
    currentDay = day
    revision++
    notice = run?.hand.length
      ? '日本時間の0時を過ぎたため挑戦を終了しました。途中の記録は登録されません。今日の配札で始めてください。'
      : '日本時間の0時を過ぎたため、配札と順位表が新しくなりました。'
    run = undefined
    scores = []
    givingUp = false
    error = ''
  }
  $effect(() => {
    if (daily && currentDay !== $jstDay) rollover($jstDay)
  })
  const showRanking = $derived(!busy && !run?.hand.length)
  $effect(() => {
    if ($online && showRanking && (!daily || currentDay === $jstDay)) void ranking()
  })
  onMount(() => {
    if (autoStart) void submit()
    const timer = window.setInterval(() => {
      if (run?.hand.length) time = run.elapsed + performance.now() - sync
    }, 50)
    return () => clearInterval(timer)
  })
  async function submit(action?: Action) {
    const day = $jstDay
    busy = true
    error = ''
    notice = ''
    try {
      const op = !action ? 'learn.race' : action.type === 'draw' ? 'learn.draw' : 'learn.play'
      const next = await call<Run>(op, { id: run?.id, step: run?.step, action, daily })
      if (daily && day !== $jstDay) return
      if (!action) {
        moves = []
      } else {
        const draw = action.type === 'draw'
        const row: MoveRecord = {
          action,
          seat: 0,
          value: '',
          text: next.log.at(-1) || '',
          clear: !next.mistake && !draw,
          penalty: next.mistake,
          revolution: false,
          drawn: draw ? next.hand.slice(-1) : [],
          out: !next.hand.length,
        }
        moves = [...moves, row]
      }
      run = next
      sync = performance.now()
      time = run.elapsed
      givingUp = false
      if (!run.hand.length) sound('win')
      else if (run.mistake) sound('error')
    } catch (e) {
      if (!daily || day === $jstDay) error = (e as Error).message
    } finally {
      busy = false
    }
  }
</script>

<section class="stack">
  <div class="spread">
    <h2>{mode.name}</h2>
    <a href="#/learn/solo">一人で遊ぶ</a>
  </div>
  {#if notice}<p role="status">{notice}</p>{/if}
  {#if !run && busy}
    <p role="status">札を配っています。</p>
  {:else if !run}
    <div class="stack panel">
      <p>{mode.deal}</p>
      <p>{raceRules}<br />{racePenalties}</p>
      <div><button class="primary" onclick={() => submit()}>開始</button></div>
    </div>
  {:else if room}
    {#if run.hand.length}
      {@const race = run}
      {#key run.id}
        <LearningTable
          {room}
          {busy}
          act={submit}
          stopwatch={elapsed(time)}
          subtitle={run.step + '手　加算 ' + run.penalty / 1000 + '秒'}
          quiz={{ title: '手札を出し切る', cards: [], text: 'あと' + run.hand.length + '枚' }}
          exercise={{ pass: false, draw: true, drawLabel: '引く +3秒' }}
        >
          {#snippet above()}
            {#if race.mistake}<p class="error" role="status">
                誤宣言で10秒加算されました。札を組み直してください。
              </p>{/if}
          {/snippet}
          <div class="row">
            {#if givingUp}
              <button class="danger" disabled={busy} onclick={() => submit()}>
                最初からやり直す
              </button>
              <button onclick={() => (givingUp = false)}>戻る</button>
            {:else}<button class="link" disabled={busy} onclick={() => (givingUp = true)}>
                やり直す
              </button>{/if}
          </div>
          {#snippet side()}
            <MoveLog {room} title="手順" labelFor={describe} />
          {/snippet}
        </LearningTable>
      {/key}
    {:else}
      <div class="spread">
        <strong class="num timer">{elapsed(time)}</strong>
        <span class="muted">{run.step}手　加算 {run.penalty / 1000}秒</span>
      </div>
      <div class="row">
        <strong class="accent">
          {run.record ? '自己ベストです。' : 'すべての札を出し切りました。'}
        </strong>
        <button class="primary" disabled={busy} onclick={() => submit()}>もう一度</button>
      </div>
    {/if}
    {#if !run.hand.length && run.log.length}<div class="row">
        <h3>手順</h3>
        {#each run.log as move}<span class="tag number">{move}</span>{/each}
      </div>{/if}
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if showRanking}
    <h3>{mode.ranking}</h3>
    {#if rankingError}
      <p class="error" role="alert">{rankingError}</p>
    {:else if scores.length}
      <table>
        <thead><tr><th>順位</th><th>名前</th><th>時間</th><th>手数</th></tr></thead>
        <tbody>
          {#each scores as item, i}
            <tr>
              <td>{i + 1}</td><td><a href={'#/user/' + item.handle}>{item.name}</a></td><td
                class="num"
              >
                {elapsed(item.time)}
              </td><td>{item.steps}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {:else}<p class="muted">まだ記録がありません。</p>{/if}
    {#if $me.guest}<small>
        日本時間の0時までに<a href="#/user/register">
          新規登録
        </a>すると、今日の自己ベストが順位表の対象になります。
      </small>{/if}
  {/if}
</section>

<style>
  .timer {
    font-size: var(--xxl);
  }
</style>
