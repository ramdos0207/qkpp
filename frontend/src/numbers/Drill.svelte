<script lang="ts">
  import { features } from '../features'
  import { cached, remember, me, numberInfo, prefs, route, sound } from '../app'
  import Surface from '../play/Surface.svelte'
  import { soloRoom } from './lesson'
  const table = soloRoom('', '', { factors: false })
  import { digits, factors, verdict, thousandAndOne } from './notation'
  import { type NumberResult, compute } from './compute'
  import { mark } from './api'
  import { addPractice, practiceLimit, practiceNote, removePractice } from './practice'
  import PracticeAdd from './PracticeAdd.svelte'
  import { explanation, familyLink, spelling, teachingText, tip, withHole } from './families'
  import { arrangeHand, arrangeLink } from './arrange'

  import { drillSets, weakCards, type Review } from './drill-cards'
  import { takeDrillRange } from './drill-range'

  const uid = $me.id
  let sets = drillSets(uid)
  const key = 'drill.' + ($me.id || 'guest')
  let memory = cached<Record<string, Review>>(key, {})
  const personal = sets.length - 1
  const reviewing = sets.length
  sets.push({
    name: '苦手な数をまとめて復習',
    list: [],
    about: 'すべての範囲から間違えた数を出題します。3回連続で正解すると復習から外れます。',
  })
  const incoming = features.stats && $route[2] === 'book' ? takeDrillRange() : undefined
  const fromBook = sets.length
  if (incoming) sets.push({ name: incoming.name, list: incoming.list, about: incoming.about })
  let mode = incoming
    ? fromBook
    : $route[2] === 'personal'
      ? personal
      : $route[2] === 'review'
        ? reviewing
        : 0
  $: weak = weakCards(sets, memory)
  let editorOpen = !sets[personal].list.length
  let input = ''
  let filter = ''
  $: filtered = sets[personal].list.filter((item) => digits(item).includes(digits(filter)))
  let listError = ''
  let card = ''
  let answer: NumberResult | undefined
  let correct = false
  let done = 0
  let right = 0
  let busy = false
  let error = ''
  let hint = false
  let mistakesOnly = false
  let history: string[] = []
  function pick() {
    const list = mode === reviewing ? weakCards(sets, memory) : sets[mode].list
    let candidates = list.filter(
      (c) => !mistakesOnly || (memory[c]?.wrong > 0 && memory[c]?.streak < 3),
    )
    if (!candidates.length) {
      card = ''
      answer = undefined
      return
    }
    if (candidates.length > 1) candidates = candidates.filter((c) => c !== card)
    const due = candidates.filter((c) => !memory[c] || memory[c].due <= Date.now())
    // Mix new material into reviews while keeping short-term mistakes in rotation.
    const choices = due.length
      ? due
      : candidates.sort((a, b) => memory[a].due - memory[b].due).slice(0, 5)
    selectCard(choices[Math.floor(Math.random() * choices.length)])
  }
  function selectCard(value: string) {
    card = value
    hint = false
    answer = undefined
    error = ''
  }
  function reset() {
    done = right = 0
    history = []
    pick()
  }
  function add() {
    listError = ''
    try {
      sets[personal].list = addPractice(uid, input)
      input = ''
      filter = ''
      mistakesOnly = false
      selectCard(sets[personal].list[0])
    } catch (e) {
      listError = (e as Error).message
    }
  }
  function remove(value: string) {
    if (
      practiceNote(uid, value) &&
      !confirm(digits(value) + 'の覚え方のメモも消えます。リストから外しますか？')
    )
      return
    listError = ''
    try {
      sets[personal].list = removePractice(uid, value)
      if (card === value) pick()
    } catch (e) {
      listError = (e as Error).message
    }
  }
  const initial =
    mode === personal && sets[personal].list.find((value) => digits(value) === $route[3])
  if (initial) card = initial
  else pick()
  async function judge(prime: boolean) {
    busy = true
    error = ''
    try {
      const result = await compute<NumberResult>({ op: 'number', input: card })
      answer = result
      mark(result.number, 'learn')
      correct = prime === result.prime
      done++
      if (correct) right++
      else history = [...new Set([...history, card])]
      sound(correct ? 'tap' : 'error')
      const record = memory[card] ?? { right: 0, wrong: 0, streak: 0, due: 0 }
      if (correct) {
        record.right++
        record.streak++
      } else {
        record.wrong++
        record.streak = 0
      }
      const delay = [10, 60, 3600, 86400, 604800, 2592000][Math.min(5, record.streak)]
      record.due = Date.now() + delay * 1000
      memory[card] = record
      remember(key, memory)
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = false
    }
  }
  $: number = digits(card)
  $: sum = Array.from(number, Number).reduce((a, b) => a + b, 0)
  $: check1001 = thousandAndOne(number)
  $: numeric = $prefs.notation === 'numbers'
  $: group = Array.from(card, (_, i) => withHole(card, card.length - 1 - i)).find((s) => tip(s))
  $: clue = answer && !answer.prime ? explanation(answer, !!answer.factors) : ''
  $: memo = hint ? practiceNote(uid, card) : ''
</script>

<div class="stack">
  <div class="spread">
    <h2>素数の暗記練習</h2>
    <span class="num">正解 {right} / {done}</span>
  </div>
  <div class="stack panel">
    <div class="form-grid">
      <label class="field">
        出題範囲
        <select bind:value={mode} disabled={busy} on:change={() => queueMicrotask(reset)}>
          {#each sets as set, i}<option value={i}>{set.name}</option>{/each}
        </select>
      </label>
      {#if mode === reviewing}
        <strong class="num">残り　{weak.length}件</strong>
      {:else}
        <label class="check">
          <input
            type="checkbox"
            bind:checked={mistakesOnly}
            disabled={busy}
            on:change={() => queueMicrotask(reset)}
          />苦手な数だけ
        </label>
      {/if}
    </div>
    <p>{sets[mode].about}</p>
    {#if features.stats && (mode === fromBook || ($route[2] === 'book' && !incoming))}
      <small>
        {incoming
          ? 'この出題範囲は画面を離れると解除されます。'
          : '図鑑の出題範囲を選び直してください。'} <a href="#/stats/book">素数図鑑へ</a>
      </small>
    {/if}
    {#if mode === personal}
      <details bind:open={editorOpen}>
        <summary>リストの編集（{sets[personal].list.length}/{practiceLimit}件）</summary>
        <div class="stack edit">
          <form class="row" on:submit|preventDefault={add}>
            <label class="field">
              数または札
              <input bind:value={input} placeholder="1213、QKなど" maxlength="32" disabled={busy} />
            </label>
            <button disabled={busy || !input.trim()}>追加</button>
          </form>
          {#if listError}<p class="error" role="alert">{listError}</p>{/if}
          {#if sets[personal].list.length}
            {#if sets[personal].list.length > 8 || filter}
              <label class="field">
                リスト内を検索
                <input
                  type="search"
                  bind:value={filter}
                  maxlength="32"
                  placeholder="数や札の一部"
                />
              </label>
            {/if}
            <div class="items">
              {#each filtered as item (item)}
                <div class="spread">
                  <button
                    class="number link"
                    disabled={busy}
                    aria-label={digits(item) + 'を練習'}
                    on:click={() => {
                      mistakesOnly = false
                      editorOpen = false
                      selectCard(item)
                    }}
                  >
                    {digits(item)}{digits(item) !== item
                      ? '（' + spelling(item, numeric) + '）'
                      : ''}
                  </button>
                  <button
                    class="link"
                    disabled={busy}
                    aria-label={digits(item) + 'をリストから外す'}
                    on:click={() => remove(item)}
                  >
                    外す
                  </button>
                </div>
              {:else}<p>該当する数はありません。</p>{/each}
            </div>
          {/if}
        </div>
      </details>
    {/if}
  </div>
  {#if card}
    <Surface
      room={table}
      {busy}
      send={async () => false}
      hideDeck
      quiz={{
        text: number,
        cards: card.includes('0') ? [] : Array.from(card),
        title: sets[mode].name,
      }}
      subtitle={answer ? '解答' : '素数か合成数かを選んでください'}
    >
      {#if answer}
        <div class="stack center">
          <h3 class:error={!correct}>{correct ? '正解です。' : 'もう一度覚えましょう。'}</h3>
          <p class="number">
            {verdict(number, answer.prime)}{#if !answer.prime && answer.factors}　{number} = {factors(
                answer.factors,
              )}{/if}
          </p>
          {#if clue}
            <p>{clue}</p>
          {:else if group}
            <p><strong>{spelling(group, numeric)}</strong>　{teachingText(tip(group), numeric)}</p>
          {/if}
          <div class="row">
            <button class="primary" on:click={pick}>次の問題</button>
            {#if features.stats}<button on:click={() => numberInfo(number)}>図鑑で見る</button>{/if}
            {#if withHole(card)}
              <a href={familyLink(withHole(card))}>最後の札を変えて練習</a>
            {/if}
            {#if arrangeHand(card)}<a href={arrangeLink(card)}>同じ札を並べ替える</a>{/if}
          </div>
          <PracticeAdd input={card} memo onAdded={(list) => (sets[personal].list = list)} />
        </div>
      {:else}
        <div class="row answers">
          <button on:click={() => judge(true)} disabled={busy}>素数</button>
          <button on:click={() => judge(false)} disabled={busy}>合成数</button>
        </div>
        <button class="link" on:click={() => (hint = !hint)}>
          {hint ? 'ヒントを閉じる' : 'ヒントを見る'}
        </button>
        {#if hint}
          {#if memo}<p class="personal-note"><strong>自分のメモ　</strong>{memo}</p>{/if}
          <p class="center">
            各桁の和は{sum}です。
            {#if number.length > 3}
              1001チェックでは<span class="number">
                {check1001.formula} = {check1001.diff}
              </span>です。
            {/if}
          </p>
        {/if}
      {/if}
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      <div class="stack" slot="side">
        <p class="muted">この端末で間違えた数は、3回続けて正解するまで「苦手な数」に残ります。</p>
        <div>
          <a href="#/learn/families">1枚ずつ変えて覚える</a>
        </div>
        <div>
          <a href={'#/learn/recall/' + (['pair', 'even', 'faces'][mode] || 'mix')}>
            手札から出す練習へ
          </a>
        </div>
        {#if history.length}
          <h3>今回間違えた数</h3>
          <div class="row">
            {#each history as item}<button on:click={() => numberInfo(digits(item))}>
                {item}
              </button>{/each}
          </div>
        {/if}
      </div>
    </Surface>
  {:else if mode === reviewing}
    <p role="status">苦手な数はありません。別の範囲に挑戦しましょう。</p>
  {:else if sets[mode].list.length}
    <p>この範囲に苦手な数はありません。出題範囲を変えてください。</p>
  {:else}<p>まだ数がありません。「リストの編集」から登録してください。</p>{/if}
</div>

<style>
  .answers {
    justify-content: center;
    gap: 8px;
  }
  .edit {
    margin-top: 16px;
  }
  form {
    align-items: end;
  }
  .items {
    max-height: 240px;
    overflow: auto;
  }
  .items .spread {
    padding: 8px 0;
    border-bottom: 2px solid var(--line);
  }
  .check {
    align-self: end;
  }
  .center {
    align-items: center;
    text-align: center;
  }
  .personal-note {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .answers button {
    font-size: var(--lg);
    min-height: 52px;
    min-width: 112px;
  }
</style>
