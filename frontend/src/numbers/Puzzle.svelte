<script lang="ts">
  import { onMount, tick } from 'svelte'
  import { call, me, route, sound, toast } from '../app'
  import Card from '../Card.svelte'
  import LearningTable from './LearningTable.svelte'
  import { puzzleRoom } from './lesson'
  import Solution from './Solution.svelte'
  import Moves from './Moves.svelte'
  import { solver, type Attempt, type Catalog, type Puzzle } from './learn'
  import { type Action, presets, isClassic, hasRule } from '../rules/types'
  import { editPosition } from './api'
  import { noCpuTurnLabel } from './position'

  const id = $route[2]
  let attempt: Attempt | undefined
  let heading: HTMLHeadingElement
  let next: Puzzle | undefined
  let error = ''
  let busy = false
  let hintOpen = false
  let reveal = false
  let score = 5
  let rated = false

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
  $: if (attempt?.finished && attempt.puzzle.collection) void recommend(attempt.puzzle)

  async function load(restart = false) {
    if (busy) return
    busy = true
    error = ''
    reveal = false
    try {
      attempt = await call<Attempt>('learn.start', { id, restart })
      hintOpen = false
      score = attempt.puzzle.vote || 5
      if (restart) {
        await tick()
        heading.focus()
      }
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = false
    }
  }
  onMount(() => void load())

  async function play(action?: Action) {
    if (!attempt || busy) return
    busy = true
    error = ''
    reveal = false
    const { nonce } = attempt
    try {
      if (action) {
        const { ticket } = await solver('learn.move', { nonce, action })
        attempt = await call<Attempt>('learn.apply', { ticket })
      } else {
        attempt = await call<Attempt>('learn.reveal', { nonce })
      }
      hintOpen = false
      if (attempt.finished) sound(attempt.won ? 'win' : 'error')
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = false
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
</div>
{#if attempt}
  {@const p = attempt.puzzle}
  {@const room = puzzleRoom(attempt)}
  {@const classic = isClassic(room.config.settings)}
  <div class="stack">
    <div class="spread">
      <h2 tabindex="-1" bind:this={heading}>{p.title}</h2>
      <strong class="num">レート　{p.rating}</strong>
    </div>
    <div class="row">
      <span class="tag">{presets[p.preset]}</span>
      {#if p.noCpuTurn}<strong>{noCpuTurnLabel}</strong>{/if}
      <small>
        {p.author} 作{p.collection ? ' ・ ' + p.collection : ''}
      </small>
    </div>
    <LearningTable
      {room}
      act={play}
      busy={busy || reveal}
      exercise={{ pass: true, draw: hasRule(room.config.settings, 'draw') }}
      done={attempt.finished}
      quiz={attempt.gaveUp
        ? {
            title: '解答を確認した局面',
            cards: attempt.field?.cards ?? [],
            text: attempt.field
              ? classic
                ? '場の札　' + attempt.field.cards.length + '枚'
                : attempt.field.value
              : '場は空です',
          }
        : undefined}
      subtitle={attempt.gaveUp
        ? 'ここまで' + attempt.log.length + '手'
        : attempt.log.length
          ? ''
          : '詰め素数大富豪'}
    >
      <div class="form-grid" slot="above">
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
        </div>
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
                : p.noCpuTurn && !attempt.log.at(-1)?.disqualified
                  ? 'CPUに手番が移ったため、負けです。'
                  : 'CPUの勝ちです。'}
          </h3>
          {#if attempt.delta}<small>
              自分のレート {attempt.delta > 0 ? '+' : ''}{attempt.delta}
            </small>{/if}
        </div>
        <div class="row">
          <button class="primary" disabled={busy} on:click={() => load(true)}> もう一度 </button>
          {#if attempt.position}<button
              on:click={() => attempt?.position && editPosition(attempt.position, attempt.log)}
            >
              局面を編集
            </button>{/if}
          {#if next}<a href={'#/learn/puzzles/' + next.id}>次の問題　{next.title}</a>{/if}
        </div>
      {:else}
        {#if busy}<small role="status">手順を計算中…</small>{/if}
        <div class="row">
          {#if reveal}
            <span>
              {p.attempted ? '解答を表示しますか？' : '今回は負けとして解答を表示しますか？'}
            </span>
            <button disabled={busy} on:click={() => play()}>解答を見る</button>
            <button on:click={() => (reveal = false)}>戻る</button>
          {:else}
            {#if !attempt.log.length && attempt.hint}
              <button
                disabled={busy}
                aria-expanded={hintOpen}
                on:click={() => (hintOpen = !hintOpen)}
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
      <div class="stack" slot="side">
        <h3>手順</h3>
        {#if attempt.log.length}
          <Moves
            label="自分とCPUの手順"
            moves={attempt.log}
            inspect={attempt.finished && !classic}
            {classic}
          />
        {:else if p.noCpuTurn}
          <p class="muted">自分の手番が続く間に、すべての札を出し切ってください。</p>
        {:else}<p class="muted">自分の手番です。先にすべての札を出し切ってください。</p>{/if}
      </div>
    </LearningTable>
    {#if attempt.solution}
      <Solution
        proof={attempt.solution}
        intended={attempt.intended}
        {classic}
        noCpuTurn={p.noCpuTurn}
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
  .pile {
    display: grid;
    gap: 8px;
    align-content: start;
  }
  .pile small {
    font-weight: 400;
  }
  @media (max-width: 767px) {
    .form-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
</style>
