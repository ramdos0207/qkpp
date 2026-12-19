<script lang="ts">
  import { features } from '../features'
  import { tick } from 'svelte'
  import { cached, jstDay, me, online, prefs, remember, route, sound } from '../app'
  import type { Action } from '../rules/types'
  import Card from '../Card.svelte'
  import LearningTable from './LearningTable.svelte'
  import { soloRoom } from './lesson'
  import { mark } from './api'
  import { digits } from './notation'
  import {
    catalogue,
    category,
    customLimit,
    family,
    familyLink,
    parseShape,
    shapes,
    spelling,
    square,
    submitted,
    teachingText,
    type Family,
    type Member,
  } from './families'
  import { blank, due, readJournal, recommend, record, type Review } from './family-reviews'
  import FamilyPicker from './FamilyPicker.svelte'
  import FamilyAnswer from './FamilyAnswer.svelte'
  import FamilyCause from './FamilyCause.svelte'

  const storage = 'families.' + ($me.id || 'guest')
  let journal = readJournal(cached(storage, {}))
  let shape = parseShape($route[2] ?? '') || recommend(catalogue[0].shapes, journal, $jstDay)
  let prefix = cached<boolean>('familyPrefix', false) === true
  let hideTotal = cached<boolean>('familyHide', false) === true
  let note = ''
  let message = ''
  let saved = ''
  let error = ''
  let storageError = ''
  let task: Family | undefined
  let initialAction: Action | undefined
  let found: string[] = []
  let wrong: string[] = []
  let incorrect = false
  let assisted = false
  let hint = false
  let clue: Member | undefined
  let recent: Member | undefined
  let busy = false
  let done = false
  let revealed = false
  let heading: HTMLElement
  let nextButton: HTMLButtonElement

  $: numeric = $prefs.notation === 'numbers'
  $: section = catalogue[category(shape)]
  $: personal = Object.keys(journal).filter((key) => !shapes.includes(key))
  $: known = [...shapes, ...personal]
  $: active = section?.shapes ?? personal
  $: progress = active.filter((key) => journal[key]?.streak).length
  $: review = known.filter((key) => journal[key]?.attempts && !journal[key].streak)
  $: ready = known.filter((key) => journal[key]?.attempts && due(journal[key]) <= $jstDay)
  $: next = recommend(active, journal, $jstDay, shape) || recommend(shapes, journal, $jstDay, shape)
  $: need = task?.primes.filter((m) => !found.includes(m.cards)) ?? []
  $: first = shape.slice(0, shape.indexOf(square))
  $: easy =
    task?.all.filter(
      (m) =>
        !/[024568]$/.test(m.number) && Array.from(m.number, Number).reduce((a, b) => a + b, 0) % 3,
    ) ?? []
  $: won = done && !revealed && !incorrect && !assisted
  $: totalVisible = done || (!hideTotal && !!section)

  function change(name: string, value?: Review) {
    const latest = readJournal(cached(storage, journal))
    if (value) {
      if (
        !latest[name] &&
        !shapes.includes(name) &&
        Object.keys(latest).filter((key) => !shapes.includes(key)).length >= customLimit
      ) {
        storageError =
          '自分の並びは' +
          customLimit +
          '件までです。「並びを作る」から不要な記録を削除してください。'
        return false
      }
      latest[name] = value
    } else delete latest[name]
    journal = latest
    if (!remember(storage, latest)) {
      storageError = '記録を保存できません。この端末の空き容量を確認してください。'
      return false
    }
    storageError = ''
    return true
  }
  function forget(name: string) {
    if (shapes.includes(name)) return
    if (change(name) && shape === name) note = ''
  }
  function saveMemo() {
    const value = { ...(journal[shape] ?? blank), note: note.trim() }
    saved = change(shape, value) ? 'この端末に保存しました。' : ''
  }
  function selectPrefix() {
    const before = shape.split(square)[0]
    initialAction = prefix && before ? { type: 'play', cards: Array.from(before) } : undefined
  }
  async function start(name: string, focus = true) {
    if (!name || busy) return
    busy = true
    task = undefined
    initialAction = undefined
    shape = name
    recent = clue = undefined
    incorrect = assisted = hint = revealed = done = false
    message = error = saved = storageError = ''
    note = journal[name]?.note ?? ''
    found = []
    wrong = []
    if (focus) {
      window.history.replaceState(window.history.state, '', familyLink(shape))
      await tick()
      heading?.focus({ preventScroll: true })
      heading?.scrollIntoView({ block: 'nearest' })
    }
    try {
      task = await family(name)
      selectPrefix()
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = false
    }
  }
  async function finish(show: boolean) {
    if (!task || done) return
    done = true
    revealed = show
    change(shape, record(journal[shape], $jstDay, !show && !assisted && !incorrect))
    if (!show) sound('win')
    await tick()
    nextButton?.focus({ preventScroll: true })
    nextButton?.scrollIntoView({ block: 'nearest' })
  }
  function play(action: Action) {
    if (!task || busy || done) return
    recent = undefined
    message = ''
    selectPrefix()
    let candidate: Member
    try {
      candidate = submitted(task, action)
    } catch (e) {
      message = (e as Error).message
      sound('error')
      return
    }
    if (found.includes(candidate.cards)) {
      message = candidate.number + 'は発見済みです。別の札で試してください。'
      return
    }
    recent = candidate
    if (!candidate.prime) {
      incorrect = true
      if (!wrong.includes(candidate.cards)) wrong = [...wrong, candidate.cards]
      sound('error')
      return
    }
    if (candidate === clue) clue = undefined
    found = [...found, candidate.cards]
    mark(candidate.number, 'learn')
    if (found.length === task.primes.length) void finish(false)
    else sound('tap')
  }
  function none() {
    if (!task || done) return
    if (!task.primes.length) void finish(false)
    else {
      incorrect = true
      recent = undefined
      message = 'この並びで作れる素数があります。□に別の札を入れてみましょう。'
      sound('error')
    }
  }
  void start(shape, false)
</script>

<div class="spread">
  <h2>1枚ずつ変えて覚える</h2>
  <a href="#/learn/drill">暗記練習へ</a>
</div>
<FamilyPicker {shape} {journal} {personal} {busy} {start} {forget} />
<div class="spread">
  <h3 tabindex="-1" bind:this={heading}>{spelling(shape, numeric)}で素数を探す</h3>
  {#if active.length}
    <small class="num">この範囲で自力正解　{progress} / {active.length}</small>
  {/if}
</div>
{#if task}
  {@const description =
    section?.description || '自分で作った並びです。素数が1つもない場合もあります。'}
  {#key task}
    <LearningTable
      room={soloRoom(task.hand, '', { factors: false })}
      {initialAction}
      {busy}
      {done}
      act={play}
      exercise={{ pass: false, draw: false, feedback: true, offline: true }}
      quiz={{
        title: shape.length + '枚出し',
        cards: Array.from(shape.replace(square, '?')),
        text: spelling(shape, numeric),
      }}
      subtitle={'出せた素数　' +
        found.length +
        (totalVisible ? ' / ' + task.primes.length : '') +
        '通り'}
    >
      <svelte:fragment slot="above">
        {#if !done}
          <p>
            □に入れる1枚と固定の札を合わせて、{shape.length}枚の素数をすべて出しましょう。毎回同じ手札を使えます。
          </p>
          <div role="status">
            {#if message}<p>{message}</p>
            {:else if recent}
              {#key recent}
                {#if recent.prime}
                  <p class="accent">
                    <b class="number">{recent.number}</b>は素数です。次の1通りを探しましょう。
                  </p>
                {:else}
                  <p>
                    <b class="number">{recent.number}</b>は合成数です。<FamilyCause
                      member={recent}
                    />
                  </p>
                {/if}
              {/key}
            {/if}
          </div>
          {#if found.length}
            <div class="row" aria-label="出せた素数" role="group">
              {#each found as cards}<b class="num">{digits(cards)}</b>{/each}
            </div>
          {/if}
        {/if}
      </svelte:fragment>
      {#if done}
        <div class="spread">
          <div role="status">
            <h3 class:accent={won}>
              {revealed
                ? '答えを確認しましょう。'
                : won
                  ? '自力正解です。'
                  : 'すべて見つけました。'}
            </h3>
            {#if !revealed && assisted}<small>ヒント使用　</small>{/if}
            {#if wrong.length}<small>間違えた数　{wrong.length}件</small>{/if}
          </div>
          <div class="row">
            <button class="primary" bind:this={nextButton} on:click={() => start(next)}>
              次の並び
            </button>
            <button on:click={() => start(shape)}>もう一度</button>
          </div>
        </div>
        <FamilyAnswer {task} {found} {wrong} {start} />
        <form class="stack memo" on:submit|preventDefault={saveMemo}>
          <label class="field">
            {spelling(shape, numeric)}の覚え方
            <textarea
              rows={2}
              maxlength={120}
              bind:value={note}
              on:input={() => (saved = '')}
              placeholder="語呂合わせや、よく間違える札など"></textarea>
          </label>
          <div class="row">
            <button>メモを保存</button>
            <small>{saved || '次回からヒントで読めます。'}</small>
          </div>
        </form>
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
          {#if !section && !found.length}<button on:click={none}>素数はない</button>{/if}
          <button on:click={() => finish(true)}>答えを見る</button>
        </div>
        {#if hint}
          <div class="stack panel">
            {#if note}<p class="note"><b>自分のメモ</b>　{note}</p>{/if}
            <p>一の位と各桁の和を使い、2・3・5で割り切れる数を除きます。</p>
            {#if easy.length}
              <div class="row">
                <strong>残る候補</strong>
                {#each easy as item}<Card card={item.rank} size={32} />{/each}
              </div>
              <small>この中にも合成数が含まれることがあります。</small>
            {:else}<p>候補は1枚も残りません。</p>{/if}
            {#if clue}
              <div class="row">
                <Card card={clue.rank} size={36} /><span>この札を□に入れてみましょう。</span>
              </div>
            {:else if need.length}
              <div><button on:click={() => (clue = need[0])}>答えの札を1枚見る</button></div>
            {/if}
          </div>
        {/if}
      {/if}
      {#if storageError}<p role="alert" class="error">{storageError}</p>{/if}
      <div class="stack" slot="side">
        <h3>{section ? teachingText(section.title, numeric) : '自分の並び'}</h3>
        <p>{teachingText(description, numeric)}</p>
        {#if section === catalogue[0]}
          <small>
            2枚で作れる素数は38個です。113には{spelling('AK', numeric)}と{spelling(
              'J3',
              numeric,
            )}の2通りがあるので、札の並びは39通りです。
          </small>
        {/if}
        {#if first && !done}
          <label class="check">
            <input
              type="checkbox"
              bind:checked={prefix}
              on:change={() =>
                queueMicrotask(() => {
                  remember('familyPrefix', prefix)
                  selectPrefix()
                })}
            />
            先頭の{first.length}枚を選んでおく
          </label>
        {/if}
        {#if section && !done}
          <label class="check">
            <input
              type="checkbox"
              bind:checked={hideTotal}
              on:change={() => queueMicrotask(() => remember('familyHide', hideTotal))}
            />
            答えの総数を隠す
          </label>
        {/if}
        <hr />
        <h3>この端末の記録</h3>
        {#if journal[shape]?.attempts}
          {@const entry = journal[shape]}
          <p>
            {entry.attempts}回練習しました。{due(entry) <= $jstDay
              ? '今日が見直しの目安です。'
              : '次の見直しは' + (due(entry) - $jstDay) + '日後です。'}
          </p>
        {/if}
        <small>ヒントや解答を使わず、合成数を出さずにすべて見つけると自力正解です。</small>
        {#if ready.length}
          <button on:click={() => start(recommend(ready, journal, $jstDay))}>
            今日の見直し　{ready.length}件
          </button>
        {/if}
        {#if review.length}
          <button on:click={() => start(recommend(review, journal, $jstDay, shape) || shape)}>
            苦手な並びを復習　{review.length}件
          </button>
        {/if}
        {#if features.stats}<small>
            {$online
              ? '自分で出した素数だけ図鑑の「学習」に記録します。'
              : 'オフラインのため図鑑には記録されません。'}
          </small>{/if}
        <a href={'#/learn/recall/' + (section?.recall || 'mix')}>手札から出す練習へ</a>
      </div>
    </LearningTable>
  {/key}
{:else if error}
  <p role="alert" class="error">{error}</p>
  <div><button on:click={() => start(shape)}>読み込み直す</button></div>
{:else}<p role="status">手札を用意しています。</p>{/if}

<style>
  .note {
    white-space: pre-wrap;
  }
  .memo {
    gap: 8px;
  }
</style>
