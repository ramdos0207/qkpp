<script lang="ts">
  import { onDestroy, tick } from 'svelte'
  import { me, route, toast, remember, cached } from '../app'
  import LearningTable from '../numbers/LearningTable.svelte'
  import PracticeMove from '../numbers/PracticeMove.svelte'
  import { mark } from '../numbers/api'
  import { formula } from '../numbers/notation'
  import type { Action } from '../rules/types'
  import Suggestions from './Suggestions.svelte'
  import {
    check,
    courses,
    deal,
    handInput,
    lesson,
    planLink,
    read,
    remaining,
    type Group,
  } from './model'

  type RecordLine = { hand: string; reverse: boolean; assisted: boolean; moves: string[] }
  const incoming = handInput($route[2] || '')
  let hand = incoming || courses[0].hand
  let reverse = !!incoming && $route[3] === 'reverse'
  let input = hand
  let inverted = reverse
  let busy = false
  let error = ''
  let invalid = $route[2] && !incoming ? '手札を読めないため、最初の例題を開きました。' : ''
  let groups: Group[] = []
  let reserved: Group | undefined
  let lock = false
  let initialAction: Action | undefined
  let assisted = false
  let mistakes = 0
  let serial = 0
  let top: HTMLElement
  let version = 0
  let copied = ''
  let hidden = false
  let owner = $me.id
  const key = (id: string) => 'plan.recent.' + (id || 'guest')
  function recent(id: string) {
    const rows = cached<RecordLine[]>(key(id), [])
    return Array.isArray(rows)
      ? rows
          .filter(
            (o) => o && typeof o.hand === 'string' && handInput(o.hand) && Array.isArray(o.moves),
          )
          .slice(0, 12)
      : []
  }
  let records = recent(owner)
  $: if (owner !== $me.id) {
    owner = $me.id
    records = recent(owner)
  }
  $: course = courses.find((c) => c.hand === hand)
  $: all = reserved ? [...groups, reserved] : groups
  $: rest = remaining(hand, all)
  $: done = !rest.length
  $: room = lesson(rest, done ? all : groups, reverse)
  $: suffix = Array.from(rest).filter((c) => 'A379JKX'.includes(c)).length
  $: best = records
    .filter((r) => r.hand === hand && r.reverse === reverse && !r.assisted)
    .sort((a, b) => a.moves.length - b.moves.length)[0]
  onDestroy(() => {
    serial++
  })
  function reset() {
    initialAction = undefined
    lock = false
    error = ''
    copied = ''
  }
  async function begin(cards: string, flip = false) {
    const h = handInput(cards)
    if (!h) {
      invalid = 'A・2〜9・T・J・Q・K・Xで1〜14枚の手札にしてください。Xは3枚までです。'
      return
    }
    serial++
    version++
    busy = false
    input = hand = h
    inverted = reverse = flip
    groups = []
    reserved = undefined
    mistakes = 0
    assisted = false
    invalid = ''
    reset()
    await tick()
    top?.scrollIntoView({ block: 'nearest' })
  }
  function revert(n: number) {
    if (busy) return
    if (n === groups.length) reserved = undefined
    else groups = groups.filter((_, i) => i !== n)
    reset()
    version++
  }
  function record(line: Group[]) {
    records = [{ hand, reverse, assisted, moves: line.map((g) => g.text) }, ...recent(owner)].slice(
      0,
      12,
    )
    if (!remember(key(owner), records))
      toast('記録を保存できませんでした。ブラウザーの空き容量を確認してください。', true)
  }
  async function act(action: Action) {
    if (action.type !== 'play' || busy || done) return
    const id = ++serial
    busy = true
    error = ''
    try {
      const g = await check(action, rest, room.view.revolution)
      if (id !== serial) return
      if (lock) reserved = g
      else groups = [...groups, g]
      if (/^[1-9][0-9]+$|^[2-9]$/.test(g.value)) mark(g.value, 'learn')
      const line = reserved ? [...groups, reserved] : groups
      if (!remaining(hand, line)) record(line)
      reset()
    } catch (e) {
      if (id === serial) {
        error = (e as Error).message
        mistakes++
      }
    } finally {
      if (id === serial) busy = false
    }
  }
  async function choose(text: string) {
    try {
      initialAction = read(text, rest)
      error = ''
      await tick()
      top.scrollIntoView({ block: 'start' })
    } catch (e) {
      toast((e as Error).message, true)
    }
  }
  async function copy() {
    const url = new URL(planLink(Array.from(hand), reverse), location.href).href
    try {
      await navigator.clipboard.writeText(url)
      toast('手札と革命の状態だけを含むリンクをコピーしました。')
    } catch {
      copied = url
    }
  }
  function forget() {
    records = []
    remember(key(owner), records)
    hidden = false
  }
</script>

<div bind:this={top} class="spread top">
  <h2>組み切り</h2>
  <div class="row">
    <strong class="num">{hand}</strong>
    <button class="link" on:click={copy}>手札を共有</button>
  </div>
</div>
{#if copied}<input
    readonly
    aria-label="手札へのリンク"
    value={copied}
    on:focus={(e) => e.currentTarget.select()}
  />{/if}
{#key version}
  <LearningTable
    {room}
    {act}
    {busy}
    {done}
    exercise={{ draw: false, pass: false, offline: true, feedback: true }}
    {initialAction}
    quiz={{
      title: done
        ? '組み切り成功'
        : reserved
          ? '最後の1組'
          : course?.title || '出せる組に分けましょう',
      text: done
        ? all.length + '手で完成'
        : reserved
          ? formula(reserved.text)
          : 'あと' + rest.length + '枚',
      cards: !done && reserved ? Array.from(reserved.take) : [],
    }}
    subtitle={done
      ? '誤宣言 ' + mistakes + '回　' + (assisted ? '候補を使用' : '自力で完成')
      : groups.length
        ? '組んだ手　' + groups.map((g) => formula(g.text)).join('　')
        : '毎回、場は空です。'}
  >
    <svelte:fragment slot="above">
      {#if error}<p role="alert">{error}</p>{/if}
      {#if !done}
        <div class="spread compact">
          {#if reserved}
            <button class="link" disabled={busy} on:click={() => revert(groups.length)}>
              最後の組を戻す
            </button>
          {:else}
            <label>
              <input type="checkbox" bind:checked={lock} disabled={busy} />次の手を最後に取っておく
            </label>
          {/if}
          {#if groups.length}
            <button class="link" disabled={busy} on:click={() => revert(groups.length - 1)}>
              1手戻す
            </button>
          {/if}
        </div>
      {/if}
    </svelte:fragment>
    {#if done}
      <div class="row">
        <button class="primary" on:click={() => begin(deal(hand.length), reverse)}>
          同じ枚数でもう1問
        </button>
        <button on:click={() => begin(hand, reverse)}>別の組み方を試す</button>
      </div>
      {#if best}<p>この手札の最近の自力記録　{best.moves.length}手</p>{/if}
      {#each all as group, i}
        <div class="spread">
          <strong class="num">
            {i + 1}手目　{formula(group.text)}{group.cut ? '　場流し' : group.flip ? '　革命' : ''}
          </strong>
          <button class="link" on:click={() => revert(i)}>手札に戻す</button>
        </div>
        <PracticeMove move={group} reverse={i ? room.view.log[i - 1].revolution : reverse} newTab />
      {/each}
    {:else}
      <details>
        <summary>組み方のヒント</summary>
        {#if course}<p>{course.hint}</p>{/if}
        <p>
          残りのうち、2桁以上の素数の末尾に使える札は{suffix}枚です。A・3・7・9・J・KとXを数えます。
        </p>
        <p>残りが偶数ばかりでも、2単独や6 = 2 × 3のような式が使えることがあります。</p>
      </details>
      <Suggestions
        hand={rest}
        reverse={room.view.revolution}
        {choose}
        {busy}
        used={() => (assisted = true)}
      />
    {/if}

    <svelte:fragment slot="side">
      {#if all.length && !done}
        <section class="stack compact">
          <h3>組んだ手</h3>
          {#each all as g, i}
            <div class="spread">
              <b class="num">{g === reserved ? '最後' : i + 1 + '手目'}　{formula(g.text)}</b>
              <button class="link" disabled={busy} on:click={() => revert(i)}>戻す</button>
            </div>
          {/each}
          <div><button disabled={busy} on:click={() => begin(hand, reverse)}>初めから</button></div>
        </section>
      {/if}
      <section class="stack compact">
        <h3>手札を選ぶ</h3>
        <label class="field">
          例題
          <select
            value={course?.hand || ''}
            disabled={busy}
            on:change={(e) => begin(e.currentTarget.value)}
          >
            <option value="" disabled>自分の手札</option>
            {#each courses as c}<option value={c.hand}>{c.title}</option>{/each}
          </select>
        </label>
        <div class="row">
          {#each [5, 7, 11] as n}<button disabled={busy} on:click={() => begin(deal(n), inverted)}>
              {n}枚配る
            </button>{/each}
        </div>
        <small class="muted">配る手札には必ず組み方があります。</small>
        <form class="stack compact" on:submit|preventDefault={() => begin(input, inverted)}>
          <label class="field">
            手札を入力
            <input
              class="num"
              bind:value={input}
              maxlength="48"
              spellcheck="false"
              placeholder="2357QK"
            />
          </label>
          <small class="muted">1〜14枚。10はT、ジョーカーはXで3枚まで。</small>
          <label><input type="checkbox" bind:checked={inverted} />革命中から始める</label>
          {#if invalid}<p role="alert">{invalid}</p>{/if}
          <div><button disabled={busy}>この手札で始める</button></div>
        </form>
      </section>
      <details>
        <summary>遊び方</summary>
        <p>
          標準ルールで、相手が毎回パスしたと考えて手札を出し切ります。ドローと誤宣言のペナルティはありません。
        </p>
        <p>
          最後の手を取っておくには、チェックして札を選び「出す」を押します。残りを組み終えると最後の手が自動で加わります。
        </p>
        <p>出した数は学習として記録します。候補を見ただけの数は記録しません。</p>
      </details>
      {#if records.length}
        <details>
          <summary>最近の組み切り　{records.length}件</summary>
          <div class="stack compact">
            <small>この端末に直近12件を保存します。</small>
            {#each records as r}
              <div class="spread">
                <button class="link num" on:click={() => begin(r.hand, r.reverse)} disabled={busy}>
                  {r.hand}{r.reverse ? '　革命' : ''}
                </button>
                <small>{r.moves.length}手　{r.assisted ? '候補あり' : '自力'}</small>
              </div>
            {/each}
            {#if hidden}
              <p>この端末の組み切り記録をすべて消しますか？</p>
              <div class="row">
                <button on:click={forget}>消す</button><button on:click={() => (hidden = false)}>
                  やめる
                </button>
              </div>
            {:else}<div>
                <button class="link" on:click={() => (hidden = true)}>記録を消す</button>
              </div>{/if}
          </div>
        </details>
      {/if}
      <a href="#/learn/solo">ひとりで遊ぶに戻る</a>
    </svelte:fragment>
  </LearningTable>
{/key}

<style>
  .top {
    scroll-margin-top: 64px;
  }
  .compact {
    font-size: var(--sm);
    gap: 8px;
  }
  p {
    font-size: var(--sm);
  }
  details p,
  details .compact {
    margin-top: 8px;
  }
  input.num {
    width: 100%;
  }
  [role='alert'] {
    color: var(--error);
  }
</style>
