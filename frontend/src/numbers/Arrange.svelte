<script lang="ts">
  import { features } from '../features'
  import { tick } from 'svelte'
  import { cached, me, online, prefs, remember, route, sound } from '../app'
  import { type Action } from '../rules/types'
  import { mark } from './api'
  import LearningTable from './LearningTable.svelte'
  import { soloRoom } from './lesson'
  import { readPractice } from './practice'
  import { spelling } from './families'
  import FamilyCause from './FamilyCause.svelte'
  import {
    arrange,
    arrangeHand,
    arrangeLink,
    canonical,
    inspect,
    orderCourses,
    orderHands,
    recommend,
    scoreKey,
    type Arrangement,
    type Play,
    type Scores,
  } from './arrange'
  import ArrangeAnswer from './ArrangeAnswer.svelte'

  const storage = 'arrange.' + ($me.id || 'guest')
  let scores = cached<Scores>(storage, {})
  if (!scores || typeof scores !== 'object' || Array.isArray(scores)) scores = {}
  const personal = [...new Set(readPractice($me.id).map(arrangeHand).filter(Boolean))]
  const courses = orderCourses.map((c) => ({ title: c.title, hands: c.hands.map(canonical) }))
  if (personal.length) courses.push({ title: '自分の暗記リスト', hands: personal })
  const pool = [...new Set([...orderHands, ...personal])]
  const direct = arrangeHand($route[2] ?? '')
  let reverse = $route[3] === 'reverse'
  let hand = direct || recommend(courses[0].hands, reverse, scores)
  let mode = courses.findIndex((c) => c.hands.includes(hand))
  let task: Arrangement | undefined
  let busy = false
  let custom = false
  let input = hand
  let badInput = ''
  let error = ''
  let message = ''
  let saved = true
  let moves: Play[] = []
  let last: Play | undefined
  let triedNone = false
  let hint = false
  let assisted = false
  let done = false
  let revealed = false
  let first = false
  let heading: HTMLElement
  let nextButton: HTMLButtonElement

  $: numeric = $prefs.notation === 'numbers'
  $: list = courses[mode]?.hands ?? [hand]
  $: completed = list.filter((h) => scores[scoreKey(h, reverse)]?.first).length
  $: missed = pool.filter((h) => scores[scoreKey(h, reverse)]?.first === false)
  $: next = recommend(list, reverse, scores, hand)
  $: strongest = task?.options[0]
  $: rank = task && last ? task.options.findIndex((m) => m.number === last?.number) + 1 : 0
  $: found = new Set(moves.filter((m) => m.prime).map((m) => m.number))
  $: top = done ? strongest : task?.options.find((m) => found.has(m.number))
  $: shown = moves.find((m) => m.number === top?.number) ?? top
  $: title = reverse ? '最小' : '最大'
  $: prompt = done
    ? strongest
      ? title + 'の素数'
      : 'すべての並びを確認'
    : top
      ? 'ここまでで' + title
      : reverse
        ? '革命中　小さい数が強い'
        : '通常　大きい数が強い'

  async function begin(name: string, group: number, flip: boolean, focus = true) {
    if (!name || busy) return
    hand = name
    mode = group
    input = hand
    reverse = flip
    busy = true
    task = last = undefined
    moves = []
    custom = triedNone = hint = assisted = done = revealed = first = false
    badInput = error = message = ''
    try {
      if (focus) {
        window.history.replaceState(
          window.history.state,
          '',
          arrangeLink(hand) + (reverse ? '/reverse' : ''),
        )
        await tick()
        heading?.focus({ preventScroll: true })
        heading?.scrollIntoView({ block: 'nearest' })
      }
      task = await arrange(hand, reverse)
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = false
    }
  }
  function pick(text: string) {
    const cards = arrangeHand(text)
    if (!cards) {
      badInput = '2〜6枚、同じ札は4枚までです。Xを1枚使うときは全体を4枚以内にしてください。'
      return
    }
    void begin(
      cards,
      courses.findIndex((c) => c.hands.includes(cards)),
      reverse,
    )
  }
  function select(i: number) {
    void begin(recommend(courses[i].hands, reverse, scores), i, reverse)
  }
  async function finish(show: boolean) {
    if (!task || done) return
    done = true
    revealed = show
    first =
      !show && !assisted && !triedNone && (task.options.length ? moves.length === 1 : !moves.length)
    if (pool.includes(hand)) {
      const updated: Scores = {}
      for (const h of pool) {
        for (const flip of [true, false]) {
          const key = scoreKey(h, flip)
          if (scores[key]) updated[key] = scores[key]
        }
      }
      updated[scoreKey(hand, reverse)] = { at: Date.now(), first }
      scores = updated
      saved = remember(storage, scores)
    }
    if (!show) sound('win')
    await tick()
    nextButton?.focus({ preventScroll: true })
    nextButton?.scrollIntoView({ block: 'nearest' })
  }
  function play(action: Action) {
    if (!task || done || busy) return
    message = ''
    last = undefined
    try {
      const attempt = inspect(task, action)
      if (moves.some((m) => m.number === attempt.number)) {
        message = attempt.number + 'は確認済みです。並びを変えてみましょう。'
        return
      }
      last = attempt
      moves = [...moves, attempt]
      if (!attempt.prime) {
        sound('error')
        return
      }
      mark(attempt.number, 'learn')
      if (attempt.number === strongest?.number) void finish(false)
      else sound('tap')
    } catch (e) {
      message = (e as Error).message
    }
  }
  function none() {
    if (!task || done || busy) return
    if (!task.options.length) void finish(false)
    else {
      triedNone = true
      message = '作れる素数があります。先頭や末尾の札を変えて試しましょう。'
      last = undefined
      sound('error')
    }
  }
  void begin(hand, mode, reverse, false)
</script>

<div class="spread">
  <h2>同じ札を並べ替える</h2>
  <a href="#/learn/families">1枚ずつ変えて覚える</a>
</div>
<div class="controls">
  <label class="field">
    練習の範囲
    <select value={mode} disabled={busy} on:change={(e) => select(Number(e.currentTarget.value))}>
      {#if mode === -1}<option value={-1} disabled>指定した手札</option>{/if}
      {#each courses as course, i}<option value={i}>{course.title}</option>{/each}
    </select>
  </label>
  <label class="field">
    手札
    <select
      value={hand}
      disabled={busy || list.length === 1}
      on:change={(e) => begin(e.currentTarget.value, mode, reverse)}
    >
      {#each list as item, i}
        {@const score = scores[scoreKey(item, reverse)]}
        <option value={item}>
          {i + 1}. {spelling(item, numeric)}{score ? (score.first ? '　自力正解' : '　復習') : ''}
        </option>
      {/each}
    </select>
  </label>
  <label class="check">
    <input
      type="checkbox"
      checked={reverse}
      disabled={busy}
      on:change={(e) => begin(hand, mode, e.currentTarget.checked)}
    />
    革命中
  </label>
</div>
<details bind:open={custom}>
  <summary>手札を指定する</summary>
  <form class="row" on:submit|preventDefault={() => pick(input)}>
    <label class="field">
      A〜Kで2〜6枚
      <input
        disabled={busy}
        maxlength="20"
        bind:value={input}
        placeholder="JKQJ"
        autocomplete="off"
        spellcheck="false"
      />
    </label>
    <button disabled={busy || !input.trim()}>練習する</button>
  </form>
  <small>10〜13はT・J・Q・Kで入力します。Xは合計4枚以内の手札で1枚まで使えます。</small>
  {#if badInput}<p class="error" role="alert">{badInput}</p>{/if}
</details>
<div class="spread">
  <h3 tabindex="-1" bind:this={heading}>{hand.length}枚で{title}の素数を作る</h3>
  {#if mode >= 0}<small class="num">この範囲で自力正解　{completed} / {list.length}</small>{/if}
</div>
{#if task}
  {#key task}
    <LearningTable
      room={soloRoom(hand, '', { factors: false, revolution: reverse })}
      {busy}
      {done}
      act={play}
      exercise={{ draw: false, pass: false, offline: true, feedback: true }}
      quiz={{
        title: prompt,
        cards: shown ? Array.from(shown.text) : [],
        text: shown?.number ?? (done ? '素数なし' : '手札' + hand.length + '枚'),
      }}
      subtitle={shown?.values.length
        ? 'X = ' + shown.values[0]
        : '確認した数　' + moves.length + '個'}
    >
      <svelte:fragment slot="above">
        {#if !done}
          <p>
            手札をすべて使います。{reverse
              ? '革命中は小さいほど強くなります。'
              : ''}もっと強い素数があれば何度でも試せます。
          </p>
          <div role="status">
            {#if message}<p>{message}</p>
            {:else if last}
              {#if last.prime}
                <p>
                  <b class="num accent">{last.number}</b>は素数です。これより強い素数が{rank -
                    1}個あります。
                </p>
              {:else}
                {#key last}<p>
                    <b class="num">{last.number}</b>は合成数です。<FamilyCause member={last} />
                  </p>{/key}
              {/if}
            {/if}
          </div>
        {/if}
      </svelte:fragment>
      {#if done}
        <div class="spread">
          <h3 class:accent={!revealed} role="status">
            {revealed ? '答えを確認しましょう。' : first ? '1回で正解です。' : '正解です。'}
          </h3>
          {#if next}
            <button
              class="primary"
              bind:this={nextButton}
              on:click={() => begin(next, mode, reverse)}
            >
              次の手札
            </button>
          {:else}
            <button class="primary" bind:this={nextButton} on:click={() => select(0)}>
              2枚出しに挑戦
            </button>
          {/if}
        </div>
        <div class="row">
          <button on:click={() => begin(hand, mode, reverse)}>もう一度</button>
          <button on:click={() => begin(hand, mode, !reverse)}>
            {reverse ? '通常時の最大' : '革命中の最小'}を探す
          </button>
        </div>
        <ArrangeAnswer {task} {moves} />
      {:else}
        <div class="spread">
          <button
            class="link"
            aria-expanded={hint}
            on:click={() => {
              assisted = true
              hint = !hint
            }}
          >
            {hint ? 'ヒントを閉じる' : 'ヒントを見る'}
          </button>
          {#if !found.size}<button on:click={none}>素数は作れない</button>{/if}
          <button on:click={() => finish(true)}>答えを見る</button>
        </div>
        {#if hint}
          <p>
            {#if strongest}
              {title}の素数は{strongest.number.length}桁で、最初の札は{spelling(
                strongest.text[0],
                numeric,
              )}です。
            {:else}
              すべての並びで合成数になります。「素数は作れない」を選びましょう。
            {/if}
          </p>
        {/if}
      {/if}
      <div slot="side" class="stack">
        <h3>確認した数</h3>
        <div class="history">
          {#each [...moves].reverse() as item}
            <div class="entry">
              <div class="spread">
                <b class="number">{item.number}</b><span class:accent={item.prime}>
                  {item.prime ? '素数' : '合成数'}
                </span>
              </div>
              <small class="number">
                {spelling(item.text, numeric)}{item.values.length ? '　X = ' + item.values[0] : ''}
              </small>
            </div>
          {:else}
            <p>
              素数を作れない手札もあります。57と1729は標準の特別な役ですが、この練習では素数だけを探します。
            </p>
          {/each}
        </div>
        <hr />
        <h3>この端末の記録</h3>
        {#if mode >= 0}
          <small>
            ヒントや解答を使わず1回で正解すると自力正解です。通常時と革命中は別々に記録します。
          </small>
        {:else}
          <small>指定した手札の成績は保存しません。</small>
        {/if}
        {#if !saved}<p class="error">保存できません。この端末の空き容量を確認してください。</p>{/if}
        {#if missed.length}
          <button on:click={() => pick(recommend(missed, reverse, scores, hand) || hand)}>
            苦手な手札を復習　{missed.length}件
          </button>
        {/if}
        {#if features.stats}<small>
            {$online
              ? '自分で出した素数だけ図鑑の「学習」に記録します。'
              : 'オフラインのため図鑑には記録されません。'}
          </small>{/if}
        <a href="#/learn/drill/personal">自分の暗記リスト</a>
        <small>暗記リストで2〜6枚の札として表せる数は、同じ手札を1問にまとめて練習できます。</small>
      </div>
    </LearningTable>
  {/key}
{:else if error}
  <p role="alert" class="error">{error}</p>
  <div><button on:click={() => begin(hand, mode, reverse)}>読み込み直す</button></div>
{:else}<p role="status">素数を調べています。</p>{/if}

<style>
  .controls {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr)) auto;
    align-items: end;
    gap: 12px;
  }
  form {
    padding: 8px 0;
    align-items: end;
  }
  form .field {
    flex: 1 1 144px;
  }
  .history {
    max-height: 280px;
    overflow: auto;
  }
  .entry {
    padding: 8px 0;
    border-bottom: 2px solid var(--line);
  }
  @media (max-width: 767px) {
    .controls {
      grid-template-columns: minmax(0, 1fr) auto;
      gap: 8px;
    }
    .controls label:first-child {
      grid-column: 1/-1;
    }
  }
</style>
