<script lang="ts">
  import { cached, call, jstDay, me, online, prefs, remember, toast } from '../app'
  import { onDestroy, tick } from 'svelte'
  import { levels } from '../play/api'
  import { replayPath } from '../play/replay'
  import type { Note } from '../play/notes'
  import { query } from '../query'
  import { moveLabels } from '../stats/find'
  import type { Sheet } from '../stats/model'
  import {
    due,
    incoming,
    keyOf,
    labels,
    marked,
    matches,
    pick,
    record,
    remove,
    schedule,
    unique,
    type Target,
    type Grade,
  } from './schedule'
  import Question from './Question.svelte'
  const arrival = incoming()
  const notes = query<Note[]>('stats.notes')
  const kinds = ['miss', 'pass', 'timeout', 'out', 'cut57', 'joker', 'factors', 'long', 'play']
  let rounds: Target[] = []
  let history: Target[] = []
  let busy = false
  let message = ''
  let source = arrival ? 'current' : 'today'
  let count = cached('revisit.count', 5)
  let mix = cached('revisit.random', true)
  let track = cached('revisit.schedule', true)
  let level = $prefs.reviewLevel
  let serial = 0
  let kind = 'miss'
  let who = 'self'
  let index = -1
  let sure = false
  let top: HTMLElement
  type Status = { grade: Grade; assisted: boolean; tried: boolean; identical: boolean }
  let responses: (Status | undefined)[] = []
  $: historyNotes = marked(($notes.data ?? []).filter((n) => n.state === 'later'))
  $: bookmarks = marked($notes.data ?? [])
  $: stored = schedule($me.id)
  $: pending = due(stored, $jstDay)
  $: fresh = historyNotes.filter((t) => !stored.some((r) => keyOf(t) === keyOf(r)))
  $: pool =
    source === 'current'
      ? (arrival?.questions ?? [])
      : source === 'notes'
        ? bookmarks
        : source === 'history'
          ? history
          : source === 'all'
            ? stored
            : unique([...pending, ...fresh])
  $: current = rounds[index]
  $: progress = responses.filter((r): r is Status => !!r)
  $: again = rounds.filter((_, i) => responses[i]?.grade === 'again')
  $: skipped = rounds.filter((_, i) => !responses[i])
  $: answered = progress.filter((r) => r.tried)
  $: last = stored.find((r) => current && keyOf(r) === keyOf(current))
  $: streak =
    last?.at === $jstDay && last.grade === 'good'
      ? Math.max(0, last.streak - 1)
      : (last?.streak ?? 0)
  onDestroy(() => {
    serial++
  })
  async function load() {
    const token = ++serial
    busy = true
    history = []
    message = ''
    try {
      const result = await call<Sheet[]>('stats.history', {
        archive: false,
        handle: '',
        search: { kind, by: who },
      })
      if (token !== serial) return
      history = matches(result).slice(0, 500)
      if (!history.length) message = '該当する着手がありません。人や手の種類を変えてみましょう。'
    } catch (e) {
      if (token === serial) message = (e as Error).message
    } finally {
      if (token === serial) busy = false
    }
  }
  function play(items: Target[], repeating = false) {
    if (!items.length) return
    remember('revisit.count', count)
    remember('revisit.random', mix)
    remember('revisit.schedule', track)
    rounds = pick(items, repeating ? items.length : count, mix)
    responses = []
    index = 0
    sure = false
  }
  async function next(status?: Status) {
    if (status && track) {
      if (!record($me.id, current, $jstDay, status.grade))
        toast('復習の予定を保存できませんでした。この端末の空き容量を確認してください。', true)
      stored = schedule($me.id)
    }
    responses = [...responses, status]
    index++
    if (index === rounds.length) {
      await tick()
      top?.scrollIntoView({ block: 'start' })
    }
  }
  function clear(target?: Target) {
    if (remove($me.id, target)) {
      stored = schedule($me.id)
      sure = false
    } else toast('予定を削除できませんでした。ブラウザの設定を確認してください。', true)
  }
  function back() {
    index = -1
    rounds = []
    responses = []
    top.scrollIntoView({ block: 'start' })
  }
  function when(day: number) {
    return day <= $jstDay
      ? '今日'
      : day === $jstDay + 1
        ? '明日'
        : new Date(day * 86400000).toISOString().slice(0, 10)
  }
</script>

<div class="stack head" bind:this={top}>
  {#if index < 0}
    <div class="spread">
      <h2>実戦の復習</h2>
      <a href="#/history/notes">局面のしおり</a>
    </div>
    <p>終局した対局から、次の1手を考えます。手番で見えた情報を使い、本譜や候補と比べます。</p>
    <div class="panel stack">
      <label class="field">
        出題する局面
        <select bind:value={source} disabled={busy}>
          {#if arrival}<option value="current">
              {arrival.name}　{arrival.questions.length}手
            </option>{/if}
          <option value="today">今日の復習　{pending.length + fresh.length}手</option>
          <option value="notes">しおり全体　{bookmarks.length}手</option>
          <option value="history">対局履歴から選ぶ</option>
          <option value="all">この端末の復習記録　{stored.length}手</option>
        </select>
      </label>
      {#if source === 'history'}
        <div class="row bottom">
          <label class="field">
            誰の手
            <select
              bind:value={who}
              on:change={() => {
                history = []
                message = ''
              }}
              disabled={busy}
            >
              <option value="self">自分</option>
              <option value="other">相手</option>
              <option value="bot">bot</option>
              <option value="winner">勝者</option>
              <option value="">全員</option>
            </select>
          </label>
          <label class="field">
            手の種類
            <select
              bind:value={kind}
              on:change={() => {
                history = []
                message = ''
              }}
              disabled={busy}
            >
              {#each kinds as k}<option value={k}>{moveLabels[k]}</option>{/each}
            </select>
          </label>
          <button on:click={load} disabled={busy || !$online}>
            {busy ? '探しています…' : '履歴を探す'}
          </button>
        </div>
        {#if history.length}<small>
            {history.length}手が対象です。各対局の最初の20件、全体で最近の500件までです。
          </small>{/if}
        {#if message}<small role="status">{message}</small>{/if}
      {:else if source === 'today'}
        <small>
          予定が来た{pending.length}手と、しおりの「あとで解く」から初めて練習する{fresh.length}手です。
        </small>
      {/if}
      {#if pool.length}
        <div class="row">
          <label class="field">
            1回の出題数
            <select bind:value={count}>
              {#each [1, 3, 5, 10, 20] as n}<option value={n}>{n}手まで</option>{/each}
            </select>
          </label>
          <label class="field">
            候補の知識
            <select bind:value={level}>
              {#each levels.slice(1) as title, i}<option value={i + 1}>{title}</option>{/each}
            </select>
          </label>
        </div>
        <div class="stack tight">
          <label class="check"><input type="checkbox" bind:checked={mix} />ランダムに出題</label>
          <label class="check">
            <input type="checkbox" bind:checked={track} />自己評価から次の復習を予定する
          </label>
          {#if track}<small>
              局面の番号と復習の予定をこの端末だけに残します。しおりの分類は変わりません。
            </small>{/if}
        </div>
        <div>
          <button disabled={!$online} class="primary" on:click={() => play(pool)}>
            {Math.min(pool.length, count)}手を復習する
          </button>
        </div>
      {:else if source !== 'history'}
        {#if !$notes.data && !$notes.error}<p>しおりを読み込んでいます。</p>
        {:else}
          <p>この範囲に復習する局面はありません。</p>
          <div class="row">
            <button
              on:click={() => {
                source = 'history'
                kind = 'miss'
                who = 'self'
                void load()
              }}
              disabled={!$online}
            >
              自分の誤宣言を探す
            </button>
            <a href="#/history">履歴から探す</a>
          </div>
        {/if}
      {/if}
      {#if $notes.error && (source === 'notes' || source === 'today')}<p role="alert" class="error">
          {$notes.error}
        </p>{/if}
    </div>
    {#if stored.length}
      <details>
        <summary>復習の予定　{stored.length}手</summary>
        <div class="stack tight">
          <small>この端末に直近200件まで保存します。予定を外しても、しおりや対局は残ります。</small>
          {#each [...stored].sort((a, b) => a.next - b.next).slice(0, 30) as row}
            <div class="spread">
              <div class="row">
                <b>{when(row.next)}</b>
                <button class="link" on:click={() => play([row])} disabled={!$online}>
                  {row.index + 1}手目
                </button>
                <small>{labels[row.grade]} ・ {row.count}回</small>
                <a href={'#' + replayPath(row.id, row.index, true)}>元の局面</a>
              </div>
              <button class="link" on:click={() => clear(row)}>予定を外す</button>
            </div>
          {/each}
          {#if stored.length > 30}<small>予定の近い順に30件を表示しています。</small>{/if}
          {#if sure}
            <p>この端末の復習予定をすべて外しますか？</p>
            <div class="row">
              <button class="danger" on:click={() => clear()}>すべて外す</button><button
                on:click={() => (sure = false)}
              >
                キャンセル
              </button>
            </div>
          {:else}<div>
              <button class="link" on:click={() => (sure = true)}>予定をリセット</button>
            </div>{/if}
        </div>
      </details>
    {/if}
    <p class="muted">
      対局履歴で絞り込んだ手や、局後検討の「まとめて振り返る」で探した手も続けて解けます。対局結果・図鑑・問題レートは変わりません。
    </p>
  {:else if current}
    {#key index}
      <Question
        target={current}
        {level}
        advance={next}
        {streak}
        count={index + 1}
        total={rounds.length}
        remember={track}
      />
    {/key}
    <div><button class="link" on:click={back}>復習を切り上げる</button></div>
  {:else}
    <h2>{progress.length}手を振り返りました</h2>
    <div class="panel stack">
      <p>
        自分で選んだ手　{answered.length}手　うち本譜と同じ　{answered.filter((r) => r.identical)
          .length}手
      </p>
      <p>ヒントや本譜を見ずに回答　{progress.filter((r) => !r.assisted).length}手</p>
      <div class="row">
        {#each Object.entries(labels) as [g, label]}<b>
            {label}　{progress.filter((r) => r.grade === g).length}手
          </b>{/each}
      </div>
      <div class="row">
        {#if again.length}<button class="primary" on:click={() => play(again, true)}>
            もう一度の{again.length}手を解く
          </button>{/if}
        {#if skipped.length}<button on:click={() => play(skipped, true)}>
            飛ばした{skipped.length}手に戻る
          </button>{/if}
        <button on:click={back}>出題を選び直す</button>
      </div>
    </div>
    {#each rounds as t, i}
      <div class="spread">
        <b>{i + 1}問目　{responses[i] ? labels[responses[i]!.grade] : '飛ばした手'}</b>
        <div class="row">
          <button on:click={() => play([t], true)} class="link">解き直す</button>
          <a href={'#' + replayPath(t.id, t.index, false, t.key)} target="_blank" rel="noopener">
            局後検討
          </a>
        </div>
      </div>
    {/each}
  {/if}
</div>

<style>
  .head {
    scroll-margin-top: 72px;
  }
  .tight {
    gap: 8px;
  }
  details .tight {
    padding-top: 12px;
  }
  .bottom {
    align-items: end;
  }
  select {
    max-width: 100%;
  }
  .muted {
    font-size: var(--sm);
  }
</style>
