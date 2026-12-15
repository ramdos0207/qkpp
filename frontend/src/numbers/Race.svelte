<script lang="ts">
  import { onMount } from 'svelte'
  import { call, me, route, sound } from '../app'
  import { type Score, type Run, elapsed } from './learn'
  import type { Action } from '../rules/types'
  import Hand from './Hand.svelte'

  const daily = $route[1] === 'daily'
  let run: Run | undefined
  let sync = 0
  let time = 0
  let busy = false
  let error = ''
  let scores: Score[] = []
  let givingUp = false
  async function ranking() {
    try {
      scores = await call<Score[]>('learn.scores', { daily })
    } catch {}
  }
  onMount(() => {
    void ranking()
    const timer = window.setInterval(() => {
      if (run?.hand.length) time = run.elapsed + performance.now() - sync
    }, 50)
    return () => clearInterval(timer)
  })
  async function submit(action?: Action) {
    busy = true
    error = ''
    try {
      const op = !action ? 'learn.race' : action.type === 'draw' ? 'learn.draw' : 'learn.play'
      run = await call<Run>(op, { id: run?.id, step: run?.step, action, daily })
      sync = performance.now()
      time = run.elapsed
      givingUp = false
      if (!run.hand.length) {
        sound('win')
        await ranking()
      } else if (run.mistake) sound('error')
    } catch (e) {
      error = (e as Error).message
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
  {:else}
    <div class="spread">
      <strong class="num timer">{elapsed(time)}</strong>
      <span class="muted">{run.step}手　加算 {run.penalty / 1000}秒</span>
    </div>
    {#if run.hand.length}
      <h3>残り {run.hand.length}枚</h3>
      {#if run.mistake}<p class="error" role="status">
          誤宣言で10秒加算されました。札を組み直してください。
        </p>{/if}
      <Hand
        cards={run.hand}
        send={submit}
        canDraw={run.remaining > 0}
        drawLabel="引く ＋3秒"
        disabled={busy}
      />
      <div class="row">
        {#if givingUp}
          <button class="danger" disabled={busy} on:click={() => submit()}>最初からやり直す</button>
          <button on:click={() => (givingUp = false)}>戻る</button>
        {:else}<button class="link" disabled={busy} on:click={() => (givingUp = true)}>
            やり直す
          </button>{/if}
      </div>
    {:else}
      <div class="row">
        <strong class="accent">
          {run.record ? '自己ベストです。' : 'すべての札を出し切りました。'}
        </strong>
        <button class="primary" disabled={busy} on:click={() => submit()}>もう一度</button>
      </div>
    {/if}
    {#if run.log.length}<div class="row">
        <h3>手順</h3>
        {#each run.log as move}<span class="tag number">{move}</span>{/each}
      </div>{/if}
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
        <a href="#/user">登録またはログイン</a>すると順位表に載ります。
      </small>{/if}
  {/if}
</section>

<style>
  .timer {
    font-size: var(--xxl);
  }
</style>
