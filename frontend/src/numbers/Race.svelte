<script lang="ts">
  import { onMount } from 'svelte'
  import { call, jstDay, me, online, route, sound } from '../app'
  import { type Score, type Run, elapsed } from './learn'
  import { raceRoom } from './lesson'
  import type { Action, MoveRecord } from '../rules/types'
  import LearningTable from './LearningTable.svelte'
  import PracticeMove from './PracticeMove.svelte'
  import { practiceParts } from './practice-parts'
  import MoveLog from '../play/Score.svelte'

  const daily = $route[1] === 'daily'
  let run: Run | undefined
  let moves: MoveRecord[] = []
  let focus = -1
  $: options =
    run && !run.hand.length ? moves.flatMap((m, i) => (practiceParts(m).length ? [i] : [])) : []
  $: selected = options.includes(focus)
    ? focus
    : (options.find((i) => moves[i].penalty) ?? options[0])
  $: room = run && raceRoom(run, moves)
  function describe(m: MoveRecord) {
    return m.penalty
      ? '誤宣言・＋10秒'
      : m.action.type === 'draw'
        ? 'ドロー・＋3秒'
        : m.out
          ? '上がり'
          : ''
  }
  let sync = 0
  let time = 0
  let busy = false
  let error = ''
  let scores: Score[] = []
  let givingUp = false
  let currentDay = $jstDay
  let notice = ''
  let revision = 0
  async function ranking() {
    const request = ++revision
    try {
      const next = await call<Score[]>('learn.scores', { daily })
      if (request === revision) scores = next
    } catch {}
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
  $: if (daily && currentDay !== $jstDay) rollover($jstDay)
  $: if ($online && (!daily || currentDay === $jstDay)) void ranking()
  onMount(() => {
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
        focus = -1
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
      if (!run.hand.length) {
        sound('win')
        await ranking()
      } else if (run.mistake) sound('error')
    } catch (e) {
      if (!daily || day === $jstDay) error = (e as Error).message
    } finally {
      busy = false
    }
  }
</script>

<section class="stack">
  <div class="spread">
    <h2>{daily ? 'デイリーチャレンジ' : 'タイムアタック'}</h2>
    <a href="#/learn/solo">ひとりで遊ぶ</a>
  </div>
  {#if notice}<p role="status">{notice}</p>{/if}
  {#if !run}
    <div class="stack panel">
      <h3>{daily ? '今日の11枚' : 'ランダムな11枚'}</h3>
      <p>素数・合成数出し・57・1729を使って、手札をすべて出し切ってください。毎回、場は空です。</p>
      <p>1枚引くと3秒、誤宣言すると10秒加算されます。</p>
      {#if daily}<small class="muted">
          配札は全員共通です。毎日0時（日本時間）に更新します。
        </small>{/if}
      <div><button class="primary" disabled={busy} on:click={() => submit()}>開始</button></div>
    </div>
  {:else if room}
    {#if run.hand.length}
      {#key run.id}
        <LearningTable
          {room}
          {busy}
          act={submit}
          stopwatch={elapsed(time)}
          subtitle={run.step + '手　加算 ' + run.penalty / 1000 + '秒'}
          quiz={{ title: '手札を出し切る', cards: [], text: 'あと' + run.hand.length + '枚' }}
          exercise={{ pass: false, draw: true, drawLabel: '引く ＋3秒' }}
        >
          <svelte:fragment slot="above">
            {#if run.mistake}<p class="error" role="status">
                誤宣言で10秒加算されました。札を組み直してください。
              </p>{/if}
          </svelte:fragment>
          <div class="row">
            {#if givingUp}
              <button class="danger" disabled={busy} on:click={() => submit()}>
                最初からやり直す
              </button>
              <button on:click={() => (givingUp = false)}>戻る</button>
            {:else}<button class="link" disabled={busy} on:click={() => (givingUp = true)}>
                やり直す
              </button>{/if}
          </div>
          <svelte:fragment slot="side">
            <MoveLog {room} title="手順" labelFor={describe} />
            <div class="panel stack">
              <h3>加算時間</h3>
              <p>1枚引くと3秒、誤宣言すると10秒加算されます。毎回、場は空です。</p>
            </div>
          </svelte:fragment>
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
        <button class="primary" disabled={busy} on:click={() => submit()}>もう一度</button>
      </div>
    {/if}
    {#if !run.hand.length && run.log.length}<div class="row">
        <h3>手順</h3>
        {#each run.log as move}<span class="tag number">{move}</span>{/each}
      </div>{/if}
    {#if !run.hand.length && options.length}
      <div class="row">
        <label class="field">
          復習する手
          <select value={selected} on:change={(e) => (focus = Number(e.currentTarget.value))}>
            {#each options as i}
              <option value={i}>
                {i + 1}手目　{moves[i].text}{moves[i].penalty ? '（誤宣言）' : ''}
              </option>
            {/each}
          </select>
        </label>
        <PracticeMove move={moves[selected]} newTab />
      </div>
    {/if}
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if !run?.hand.length}
    <h3>{daily ? '今日の順位' : '最速記録'}</h3>
    {#if scores.length}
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
