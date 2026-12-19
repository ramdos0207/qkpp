<script lang="ts">
  import { onDestroy, onMount, tick } from 'svelte'
  import { numberInfo, online } from '../app'
  import Hand from '../play/Hand.svelte'
  import Surface from '../play/Surface.svelte'
  import Card from '../Card.svelte'
  import Played from '../play/Played.svelte'
  import PracticeMove from '../numbers/PracticeMove.svelte'
  import { notation, formula } from '../numbers/notation'
  import { eventLabel } from '../play/draft'
  import { cardsOnly } from '../play/mode'
  import { replayPath } from '../play/replay'
  import { levels, type Send } from '../play/api'
  import { shift } from '../play/variation'
  import type { Action } from '../rules/types'
  import { answer, loadQuestion, type Trial, type Attempt } from './question'
  import { labels, days, type Grade, type Target } from './schedule'
  import { planLink } from '../plans/model'

  export let target: Target
  export let level: number
  export let advance: (result?: {
    grade: Grade
    assisted: boolean
    tried: boolean
    identical: boolean
  }) => void
  export let streak: number
  export let count: number
  export let total: number
  export let remember: boolean

  let trial: Trial | undefined
  let attempt: Attempt | undefined
  let revealed = false
  let assisted = false
  let busy = false
  let issue = ''
  let hint = 0
  let live = true
  let heading: HTMLElement
  let anchor: HTMLElement
  $: path = '#' + replayPath(target.id, target.index, false, target.key)
  $: frozen = busy || !$online
  $: member = trial?.position.view.turn ?? 0
  $: first = trial?.position.candidates[0]
  $: classic = trial ? cardsOnly(trial.source.config.settings) : false
  $: base = trial?.source.config.settings.base ?? 10
  $: initial = trial?.position.winRates[member] ?? 0
  $: link =
    trial && !classic && base === 10
      ? planLink(trial.position.view.hands[member], trial.position.view.revolution)
      : ''
  async function load() {
    busy = true
    issue = ''
    try {
      const next = await loadQuestion(target, level)
      if (live) trial = next
    } catch (e) {
      if (live) issue = (e as Error).message
    } finally {
      if (live) busy = false
    }
  }
  onMount(() => {
    void load()
    heading.focus({ preventScroll: true })
    heading.scrollIntoView({ block: 'start' })
  })
  onDestroy(() => {
    live = false
  })

  async function reveal() {
    revealed = true
    issue = ''
    await tick()
    anchor?.scrollIntoView({ block: 'nearest' })
  }
  const send: Send = async (op, data) => {
    const { index, action } = data as { index: number; action: Action }
    if (frozen || revealed || op !== 'action' || !trial || index !== target.index) return false
    busy = true
    issue = ''
    try {
      const result = await answer(target, trial, action, level)
      if (!live) return false
      attempt = result
      await reveal()
      return true
    } catch (e) {
      if (live) issue = (e as Error).message
      return false
    } finally {
      if (live) busy = false
    }
  }
  function tryAgain() {
    attempt = undefined
    revealed = false
    assisted = true
    hint = 0
    heading.scrollIntoView({ block: 'start' })
  }
  function next(grade: Grade) {
    advance({ grade, assisted: assisted || !attempt, tried: !!attempt, identical: !!attempt?.same })
  }
</script>

<div class="spread heading" tabindex="-1" bind:this={heading}>
  <h2>実戦の復習　<span class="num">{count} / {total}</span></h2>
  <button class="link" disabled={busy} on:click={() => advance()}>この手を飛ばす</button>
</div>
{#if trial}
  {@const sample = trial.sample}
  {@const settings = sample.config.settings}
  <Surface
    room={sample}
    {send}
    busy={frozen || revealed}
    hideDeck={revealed}
    showNames
    inspect={numberInfo}
    subtitle={revealed
      ? '回答前の場'
      : sample.players[member].name + 'の手番　' + (target.index + 1) + '手目'}
  >
    {#if !revealed}
      {#if issue}<p class="error" role="alert">{issue}</p>{/if}
      <Hand room={sample} busy={frozen} {send} localHints={async () => []} />
      <div class="spread">
        <div class="row">
          {#if first && hint < 2}
            <button
              class="link"
              disabled={busy}
              on:click={() => {
                assisted = true
                hint++
              }}
            >
              {hint ? '先頭の札を見る' : '候補の枚数を見る'}
            </button>
          {/if}
        </div>
        <button disabled={busy} on:click={() => reveal()}>本譜と候補を見る</button>
      </div>
      {#if hint && first}
        <div class="row" role="status">
          <b>{levels[level]}の候補</b>
          {#if first.action.type === 'play'}
            <span>
              {first.action.cards?.length}枚出し{first.action.factors?.length ? '・合成数出し' : ''}
            </span>
            {#if hint > 1 && first.action.cards?.length}<Card
                card={first.action.cards[0]}
                size={40}
              />{/if}
          {:else}{notation(first.action)}{/if}
        </div>
      {/if}
      <small class="muted">本譜を伏せて次の1手を考えましょう。ドローやパスも1手です。</small>
    {:else}
      <div class="panel stack answer" bind:this={anchor} aria-live="polite">
        <div class="spread">
          <h3>
            {attempt
              ? attempt.played.penalty
                ? '誤宣言です'
                : attempt.played.out
                  ? 'この手で上がれます'
                  : attempt.same
                    ? '本譜と同じ手です'
                    : attempt.candidate >= 0
                      ? '候補にある手です'
                      : '別の手を試しました'
              : '本譜を確認'}
          </h3>
          <button class="link" on:click={tryAgain}>選び直す</button>
        </div>
        <div class="compare">
          {#each attempt ? [attempt.played, trial.original] : [trial.original] as move, i}
            {@const own = !!attempt && !i}
            {@const rate = own ? attempt?.after.winRates[member] : trial.actual}
            <div class="stack move">
              <b>{own ? 'あなたの手' : '本譜'}</b>
              {#if move.action.cards?.length}<Played
                  action={move.action}
                  {classic}
                  {base}
                  size={32}
                />{/if}
              <div class="scroll num">{move.text}</div>
              {#if eventLabel(move)}
                <strong class:error={move.penalty}>{eventLabel(move, sample.players)}</strong>
              {/if}
              {#if rate != null}<small class="num">
                  推定勝率 {rate.toFixed(1)}%（{shift(initial, rate)}ポイント）
                </small>{/if}
              <PracticeMove {settings} {move} reverse={sample.view.revolution} newTab />
            </div>
          {/each}
        </div>
        {#if trial.position.comment}<p>本譜　{trial.position.comment}</p>{/if}
        <small>
          候補以外にも良い手はあります。かっこ内は着手前の推定勝率{initial.toFixed(
            1,
          )}%からの変化です。
        </small>
      </div>
      <div class="stack assessment">
        <b>次もこの局面で手が浮かびそうですか？</b>
        <div class="row">
          {#each Object.entries(labels) as [g, label]}
            {@const grade = g as Grade}
            {@const when = days(grade, streak)}
            <button on:click={() => next(grade)}>
              {label}{#if remember && !target.key}<small>
                  {when === 0 ? '今日' : when === 1 ? '明日' : when + '日後'}
                </small>{/if}
            </button>
          {/each}
        </div>
        {#if target.key}<small>招待キーで開いた局面はこの回だけの復習です。</small>{/if}
      </div>
      <div class="row">
        <a href={path} target="_blank" rel="noopener">局後検討で続きを試す</a>
        {#if link}<a href={link} target="_blank" rel="noopener">この手札で組み切り</a>{/if}
      </div>
    {/if}
    <svelte:fragment slot="side">
      <section class="stack">
        <h3>{sample.label}</h3>
        {#if revealed}
          <b>{levels[level]}の候補</b>
          {#each trial.position.candidates as candidate, i}
            <div class="stack move">
              <strong class="num scroll">
                {formula(candidate.text)}{attempt?.candidate === i ? '　選んだ手' : ''}
              </strong>
              <p>{candidate.reason}</p>
              {#if candidate.line && candidate.line.length > 1}
                <small>
                  {candidate.line.some((a) => a.type === 'pass')
                    ? '相手がパスした場合'
                    : '上がりまで'}
                </small>
                <div class="num scroll">{candidate.line.map(notation).join(' → ')}</div>
              {/if}
              <PracticeMove move={candidate} {settings} reverse={sample.view.revolution} newTab />
            </div>
          {:else}
            <p>この知識の範囲で候補は見つかりませんでした。</p>
          {/each}
        {:else}
          <p>実戦の手番の人が見られる札で考えます。結果や候補は回答後に表示します。</p>
        {/if}
        {#each sample.view.hands as cards, i}
          {#if i !== member && cards.some((c) => c !== '?')}
            <div>
              <b>{sample.players[i].name}の公開された札</b>
              <div class="row">
                {#each cards as card}<Card {card} size={32} />{/each}
              </div>
            </div>
          {/if}
        {/each}
      </section>
    </svelte:fragment>
  </Surface>
{:else if issue}
  <p role="alert" class="error">{issue}</p>
  <div class="row">
    <button on:click={load} disabled={frozen}>読み直す</button>
    <button on:click={() => advance()}>次に進む</button>
  </div>
{:else}
  <p role="status">対局から局面を読み込んでいます。</p>
{/if}

<style>
  .heading {
    scroll-margin-top: 72px;
  }
  .heading:focus {
    outline: none;
  }
  .answer {
    gap: 8px;
  }
  .compare {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 16px;
  }
  .move,
  .assessment {
    gap: 8px;
    min-width: 0;
  }
  .assessment button {
    display: grid;
    gap: 4px;
  }
  small {
    font-size: var(--sm);
    font-weight: 400;
  }
  @media (max-width: 767px) {
    .compare {
      grid-template-columns: minmax(0, 1fr);
      gap: 12px;
    }
    .answer {
      padding: 12px;
    }
  }
</style>
