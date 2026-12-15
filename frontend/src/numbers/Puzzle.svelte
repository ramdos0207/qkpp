<script lang="ts">
  import { onMount } from 'svelte'
  import { call, me, route, sound, toast } from '../app'
  import Card from '../Card.svelte'
  import Hand from './Hand.svelte'
  import Solution from './Solution.svelte'
  import { solver, type Attempt } from './learn'
  import { type Action, presets } from '../rules/types'
  import { editPosition } from './api'

  const id = $route[2]
  let attempt: Attempt | undefined
  let error = ''
  let busy = false
  let reveal = false
  let score = 5
  let rated = false
  async function load(restart = false) {
    busy = true
    error = ''
    reveal = false
    try {
      attempt = await call<Attempt>('learn.start', { id, restart })
      score = attempt.puzzle.vote || 5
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
    const nonce = attempt.nonce
    try {
      if (action) {
        const { ticket } = await solver('learn.move', { nonce, action })
        attempt = await call<Attempt>('learn.apply', { ticket })
      } else {
        attempt = await call<Attempt>('learn.reveal', { nonce })
      }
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

<a href="#/learn/puzzles">詰め素数大富豪の一覧</a>
{#if attempt}
  {@const p = attempt.puzzle}
  <div class="stack">
    <div class="spread">
      <h2>{p.title}</h2>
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
              {#each [...attempt.deck, ...attempt.discard] as card}<Card
                  {card}
                  size={40}
                />{:else}なし{/each}
            </div>
          </div>
        </div>
        <div class="row field">
          <span>場</span>
          {#if attempt.field}
            {#each attempt.field.cards as card}<Card {card} size={44} />{/each}
            <strong class="num">{attempt.field.value}</strong>
          {:else}<span>空</span>{/if}
          {#if attempt.revolution}<span>革命中</span>{/if}
        </div>
        {#if attempt.finished}
          <div class="row">
            <h3 class:accent={attempt.won}>
              {attempt.won
                ? '正解です。'
                : attempt.gaveUp
                  ? '解答を表示しました。'
                  : 'CPUの勝ちです。'}
            </h3>
            {#if attempt.delta}<small>
                問題レート {attempt.delta > 0 ? '+' : ''}{attempt.delta}
              </small>{/if}
          </div>
          <div class="row">
            <button class="primary" disabled={busy} on:click={() => load(true)}>もう一度</button>
            {#if attempt.position}<button
                on:click={() => attempt?.position && editPosition(attempt.position)}
              >
                局面を編集
              </button>{/if}
          </div>
        {:else}
          <div class="spread">
            <h3>自分の手札</h3>
            {#if busy}<small role="status">手順を計算中…</small>{/if}
          </div>
          <Hand
            cards={attempt.hands[0]}
            send={play}
            disabled={busy}
            canPass
            canDraw={!attempt.drew &&
              p.preset !== 'classic' &&
              attempt.deck.length + attempt.discard.length > 0}
            classic={p.preset === 'classic'}
          />
          <div class="row">
            {#if reveal}
              <span>未クリアで解答を表示しますか？</span>
              <button disabled={busy} on:click={() => play()}>解答を見る</button>
              <button on:click={() => (reveal = false)}>戻る</button>
            {:else}
              <button class="link" disabled={busy} on:click={() => (reveal = true)}>
                解答を見る
              </button>
              {#if attempt.log.length}<button
                  class="link"
                  disabled={busy}
                  on:click={() => load(true)}
                >
                  局面を戻す
                </button>{/if}
            {/if}
          </div>
        {/if}
        {#if error}<p role="alert" class="error">{error}</p>{/if}
      </div>
      <div class="stack">
        <h3>手順</h3>
        {#if attempt.log.length}
          <div class="scroll">
            <table>
              <tbody>
                {#each attempt.log as entry}
                  <tr>
                    <td>{entry.seat ? 'CPU' : '自分'}</td>
                    <td class="num" class:error={entry.penalty}>{entry.text}</td>
                    <td>
                      {entry.out
                        ? '上がり'
                        : entry.penalty
                          ? '誤宣言'
                          : entry.clear
                            ? '場流し'
                            : ''}
                    </td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {:else}<p class="muted">自分の手番です。先にすべての札を出し切ってください。</p>{/if}
      </div>
    </div>
    {#if attempt.solution}
      <Solution proof={attempt.solution} intended={attempt.intended} />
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
