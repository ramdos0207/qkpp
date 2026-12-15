<script lang="ts">
  import { cached, remember, me, numberInfo, route, sound } from '../app'
  import Surface from '../play/Surface.svelte'
  import { soloRoom } from './lesson'
  const table = soloRoom('', '', { factors: false })
  import { digits, factors, ranks, verdict, thousandAndOne } from './notation'
  import { type NumberResult, compute } from './compute'
  import { mark } from './api'
  import { addPractice, practiceLimit, readPractice, removePractice } from './practice'
  import { familyLink, withHole } from './families'
  import { arrangeHand, arrangeLink } from './arrange'

  const pool = Array.from(ranks.slice(0, -1))
  const two = pool.flatMap((first) => Array.from('A379JK', (last) => first + last))
  const uid = $me.id
  let sets = [
    {
      name: '2枚出し',
      list: two,
      about: '末尾に置ける札を中心に、Q7とQKのような絵札の組み合わせを覚えます。',
    },
    {
      name: '3枚で偶数を使う',
      list: [
        '88A',
        '883',
        '887',
        '889',
        'QT7',
        'QT9',
        'QTA',
        '8Q3',
        'TQJ',
        'QTK',
        'QQ3',
        '46J',
        '42K',
        '86K',
        '44A',
        '447',
        '449',
        '4T3',
        '6T7',
        '683',
        '66A',
        '667',
        '86J',
        'T87',
        'T83',
        '8T9',
        'TT9',
        '4QJ',
      ],
      about: '手元に残りがちな偶数札を2枚ずつ消費する組み合わせです。',
    },
    {
      name: '絵札の切り札',
      list: [
        'KTJ',
        'KJJ',
        'KQJ',
        'KJK',
        'KKJ',
        'JQK',
        'TJK',
        'JTK',
        'QQK',
        'QQJ',
        'QJJ',
        'QKT',
        'KTQJ',
        'KJQJ',
        'KTJK',
        'KQJK',
        'KQQJ',
        'KKQJ',
        'KKKJ',
        'QKQK',
        'JQJK',
        'KJTK',
        'TKQJ',
        'JJQK',
      ],
      about: '3枚以上の強い絵札の組み合わせと、素数に見える合成数を見分けます。',
    },
    {
      name: '1001チェック',
      list: [
        '6727',
        'A33A',
        'A729',
        '237A',
        '9947',
        '2T3',
        '7A83',
        '987A',
        '88663',
        'JK3',
        '3599',
        '6993',
        'AAK',
        '37K',
        'J37',
        'K997',
        'KQ3',
        'KK7',
        '3A57',
        '5A99',
        '7567',
        '37T9',
        '357A',
        '6297',
      ],
      about: '下3桁と残りの桁の差を使って、7・11・13の倍数を見抜きます。',
    },
    {
      name: '自分の暗記リスト',
      list: readPractice(uid),
      about: 'この端末で登録した数を練習します。判定結果や詰めの復習からも追加できます。',
    },
  ]
  type Review = { right: number; wrong: number; streak: number; due: number }
  const key = 'drill.' + ($me.id || 'guest')
  let memory = cached<Record<string, Review>>(key, {})
  const personal = sets.length - 1
  let mode = $route[2] === 'personal' ? personal : 0
  let editorOpen = !sets[personal].list.length
  let input = ''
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
    const list = sets[mode].list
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
    card = choices[Math.floor(Math.random() * choices.length)]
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
      mistakesOnly = false
      reset()
    } catch (e) {
      listError = (e as Error).message
    }
  }
  function remove(value: string) {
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
      <label class="check">
        <input
          type="checkbox"
          bind:checked={mistakesOnly}
          disabled={busy}
          on:change={() => queueMicrotask(reset)}
        />苦手な数だけ
      </label>
    </div>
    <p>{sets[mode].about}</p>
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
            <div class="items">
              {#each sets[personal].list as item (item)}
                <div class="spread">
                  <span class="number">
                    {digits(item)}{digits(item) !== item ? '（' + item + '）' : ''}
                  </span>
                  <button
                    class="link"
                    disabled={busy}
                    aria-label={digits(item) + 'をリストから外す'}
                    on:click={() => remove(item)}
                  >
                    外す
                  </button>
                </div>
              {/each}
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
          <div class="row">
            <button class="primary" on:click={pick}>次の問題</button>
            <button on:click={() => numberInfo(number)}>図鑑で見る</button>
            {#if withHole(card)}
              <a href={familyLink(withHole(card))}>最後の札を変えて練習</a>
            {/if}
            {#if arrangeHand(card)}<a href={arrangeLink(card)}>同じ札を並べ替える</a>{/if}
          </div>
        </div>
      {:else}
        <div class="row answers">
          <button on:click={() => judge(true)} disabled={busy}>素数</button>
          <button on:click={() => judge(false)} disabled={busy}>合成数</button>
        </div>
        <button class="link" on:click={() => (hint = !hint)}>
          {hint ? 'ヒントを閉じる' : 'ヒントを見る'}
        </button>
        {#if hint}<p class="center">
            各桁の和は{sum}です。
            {#if number.length > 3}
              1001チェックでは<span class="number">
                {check1001.formula} = {check1001.diff}
              </span>です。
            {/if}
          </p>{/if}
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
  .answers button {
    font-size: var(--lg);
    min-height: 52px;
    min-width: 112px;
  }
</style>
