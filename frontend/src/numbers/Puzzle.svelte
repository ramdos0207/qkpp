<script lang="ts">
  import { onMount, tick } from 'svelte'
  import { call, go, me, route, sound, toast } from '../app'
  import Card from '../Card.svelte'
  import Hand from './Hand.svelte'
  import Solution from './Solution.svelte'
  import Study from './Study.svelte'
  import Moves from './Moves.svelte'
  import { solver, type Attempt, type Catalog, type Puzzle } from './learn'
  import { type Action, presets } from '../rules/types'
  import { editPosition } from './api'

  const id = $route[2]
  const history = $route[1] === 'review'
  const record = history ? $route[3] : ''
  let attempt: Attempt | undefined
  let heading: HTMLHeadingElement
  let next: Puzzle | undefined
  let error = ''
  let busy = false
  let analyzing = false
  let marked = false
  let hintOpen = false
  let spent = 0
  let start: number | undefined
  let reveal = false
  let score = 5
  let rated = false

  function stopTime() {
    if (start !== undefined) spent += performance.now() - start
    start = undefined
  }
  function resumeTime() {
    if (!document.hidden && attempt && !attempt.finished && !busy && start === undefined)
      start = performance.now()
  }
  function newTurn() {
    start = undefined
    spent = 0
    marked = hintOpen = false
  }
  async function recommend(puzzle: Puzzle) {
    try {
      const { items } = await call<Catalog>('learn.catalog')
      next = items
        .filter(
          (p) =>
            !p.solved &&
            p.id !== puzzle.id &&
            p.official === puzzle.official &&
            p.handle === puzzle.handle &&
            p.author === puzzle.author &&
            p.collection === puzzle.collection,
        )
        .sort((a, b) => a.rating - b.rating)[0]
    } catch {
      next = undefined
    }
  }
  $: if (attempt?.finished && attempt.puzzle.collection && !history) void recommend(attempt.puzzle)

  async function load(restart = false, index?: number) {
    if (busy || analyzing) return
    stopTime()
    busy = true
    error = ''
    reveal = false
    try {
      if (history && !record)
        throw new Error('解答が指定されていません。復習の一覧から選んでください。')
      if (history && !restart && index === undefined) {
        attempt = await call<Attempt>('learn.puzzle', { id, record })
      } else {
        const data = index !== undefined ? { id, record: attempt?.nonce, index } : { id, restart }
        const active = await call<Attempt>('learn.start', data)
        if (history) {
          go('/learn/puzzles/' + id)
          return
        }
        attempt = active
      }
      newTurn()
      score = attempt.puzzle.vote || 5
      if (restart || index !== undefined) {
        await tick()
        heading.focus()
      }
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = false
      resumeTime()
    }
  }
  onMount(() => {
    void load()
    const visibility = () => (document.hidden ? stopTime() : resumeTime())
    document.addEventListener('visibilitychange', visibility)
    return () => document.removeEventListener('visibilitychange', visibility)
  })
  async function play(action?: Action) {
    if (!attempt || busy) return
    stopTime()
    busy = true
    error = ''
    reveal = false
    const data = { nonce: attempt.nonce, ms: Math.round(spent), marked: marked || !action }
    try {
      if (action) {
        const { ticket } = await solver('learn.move', { ...data, action })
        attempt = await call<Attempt>('learn.apply', { ticket })
      } else {
        attempt = await call<Attempt>('learn.reveal', data)
      }
      newTurn()
      if (attempt.finished) sound(attempt.won ? 'win' : 'error')
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = false
      resumeTime()
    }
  }
  async function vote() {
    try {
      await call('learn.vote', { id, score })
      rated = true
      toast('作品を評価しました。')
    } catch (e) {
      toast((e as Error).message, true)
    }
  }
</script>

<div class="spread">
  <a href="#/learn/puzzles">詰め素数大富豪の一覧</a>
  {#if history}<a href="#/learn/review">復習に戻る</a>{/if}
</div>
{#if attempt}
  {@const p = attempt.puzzle}
  <div class="stack">
    <div class="spread">
      <h2 tabindex="-1" bind:this={heading}>{p.title}</h2>
      <strong class="num">レート　{p.rating}</strong>
    </div>
    <div class="row">
      <span class="tag">{presets[p.preset]}</span><small>
        {p.author} 作{p.collection ? ' ・ ' + p.collection : ''}
      </small>
    </div>
    <div class="columns">
      <div class="stack">
        <div class="form-grid">
          <div class="pile">
            <h3>CPUの手札</h3>
            <div class="row">
              {#each attempt.hands[1] as card}<Card {card} size={44} />{:else}なし{/each}
            </div>
          </div>
          <div class="pile">
            <h3>山札 <small class="muted">左から引く順</small></h3>
            <div class="row">
              {#each attempt.deck as card}<Card {card} size={40} />{:else}なし{/each}
            </div>
            {#if attempt.discard.length}
              <small>{p.preset === 'classic' ? '捨て札' : '山札が尽きたら補充'}</small>
              <div class="row">
                {#each attempt.discard as card}<Card {card} size={36} />{/each}
              </div>
            {/if}
          </div>
        </div>
        <div class="row field">
          <span>場</span>
          {#if attempt.field}
            {#each attempt.field.cards as card}<Card {card} size={44} />{/each}
            {#if p.preset !== 'classic'}<strong class="num">{attempt.field.value}</strong>
            {:else if attempt.field.stair}<strong>階段</strong>{/if}
          {:else}<span>空</span>{/if}
          {#if attempt.revolution}<span>革命中</span>{/if}
        </div>
        {#if attempt.finished}
          {#if attempt.hands[0].length}
            <div class="row">
              <span>残った手札</span>
              {#each attempt.hands[0] as card}<Card {card} size={40} />{/each}
            </div>
          {/if}
          <div class="row">
            <h3 class:accent={attempt.won}>
              {attempt.won
                ? '正解です。'
                : attempt.gaveUp
                  ? '解答を表示しました。'
                  : 'CPUの勝ちです。'}
            </h3>
            {#if attempt.delta}<small>
                自分のレート {attempt.delta > 0 ? '+' : ''}{attempt.delta}
              </small>{/if}
          </div>
          <div class="row">
            <button class="primary" disabled={busy || analyzing} on:click={() => load(true)}>
              もう一度
            </button>
            {#if attempt.position}<button
                on:click={() => attempt?.position && editPosition(attempt.position)}
              >
                局面を編集
              </button>{/if}
            {#if next}<a href={'#/learn/puzzles/' + next.id}>次の問題　{next.title}</a>{/if}
          </div>
        {:else}
          <div class="spread">
            <h3>自分の手札</h3>
            {#if busy}<small role="status">手順を計算中…</small>{/if}
          </div>
          <Hand
            cards={attempt.hands[0]}
            send={play}
            disabled={busy || reveal}
            canPass
            canDraw={!attempt.drew &&
              p.preset !== 'classic' &&
              attempt.deck.length + attempt.discard.length > 0}
            classic={p.preset === 'classic'}
          />
          <div class="row">
            {#if reveal}
              <span>
                {p.attempted ? '解答を表示しますか？' : '今回は負けとして解答を表示しますか？'}
              </span>
              <button disabled={busy} on:click={() => play()}>解答を見る</button>
              <button on:click={() => (reveal = false)}>戻る</button>
            {:else}
              <label class="check">
                <input type="checkbox" bind:checked={marked} disabled={busy} />この手を復習
              </label>
              {#if !attempt.log.length && attempt.hint}
                <button
                  disabled={busy}
                  aria-expanded={hintOpen}
                  on:click={() => {
                    hintOpen = !hintOpen
                    if (hintOpen) marked = true
                  }}
                >
                  {hintOpen ? 'ヒントを閉じる' : 'ヒントを見る'}
                </button>
              {/if}
              <button class="link" disabled={busy} on:click={() => (reveal = true)}>
                解答を見る
              </button>
              {#if attempt.log.length}<button
                  class="link"
                  disabled={busy}
                  on:click={() => load(true)}
                >
                  最初からやり直す
                </button>{/if}
            {/if}
          </div>
          {#if hintOpen && attempt.hint}<p role="status">{attempt.hint}</p>{/if}
        {/if}
        {#if error}<p role="alert" class="error">{error}</p>{/if}
      </div>
      <div class="stack">
        <h3>手順</h3>
        {#if attempt.log.length}
          <Moves
            label="自分とCPUの手順"
            moves={attempt.log}
            inspect={attempt.finished && p.preset !== 'classic'}
            classic={p.preset === 'classic'}
          />
        {:else}<p class="muted">自分の手番です。先にすべての札を出し切ってください。</p>{/if}
      </div>
    </div>
    {#if attempt.solution}
      {#if attempt.study.length}
        {#key attempt.nonce}
          <Study {attempt} {busy} bind:working={analyzing} retry={(i) => load(false, i)} />
        {/key}
      {/if}
      <Solution
        proof={attempt.solution}
        intended={attempt.intended}
        classic={p.preset === 'classic'}
      />
      {#if !$me.guest && !p.mine}
        <div class="row">
          <label class="field">
            作品の評価
            <select bind:value={score} on:change={() => (rated = false)}>
              {#each [1, 2, 3, 4, 5] as n}<option value={n}>{n} / 5</option>{/each}
            </select>
          </label>
          <button on:click={vote} disabled={rated}>{rated ? '評価済み' : '評価する'}</button>
        </div>
      {/if}
    {/if}
  </div>
{:else if error}
  <p role="alert" class="error">{error}</p>
  <div><button on:click={() => load()}>再読み込み</button></div>
{:else}<p>問題を読み込んでいます。</p>{/if}

<style>
  .columns {
    display: grid;
    gap: 24px;
    grid-template-columns: minmax(0, 2fr) minmax(0, 1fr);
  }
  .field {
    display: flex;
    gap: 16px;
    min-height: 96px;
    padding: 16px;
    background: var(--accent-fill);
    color: var(--on-accent);
    border-radius: var(--large-radius);
  }
  .field strong {
    font-size: var(--xl);
  }
  .pile {
    display: grid;
    gap: 8px;
    align-content: start;
  }
  .pile small {
    font-weight: 400;
  }
  @media (max-width: 767px) {
    .columns {
      grid-template-columns: minmax(0, 1fr);
    }
    .form-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
</style>
