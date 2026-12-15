<script lang="ts">
  import { practice } from '../revisit/schedule'
  import { onDestroy } from 'svelte'
  import { call, online } from '../app'
  import { levels, type Active } from './api'
  import { notation } from '../numbers/notation'
  import { needsReview, decisionChange, labelForDecision, type Decision } from './scan'
  export let room: Active
  export let history: number[][]
  export let secret: string
  export let repertoire: number
  export let decisions: Map<number, Decision>
  export let seat: number
  export let opened: boolean
  export let busy: boolean
  export let chooseKnowledge: (value: number) => void
  export let pause: () => void
  export let go: (index: number, hidden: boolean) => void
  let scope = 'attention'
  let limit = 10
  let running = false
  let issue = ''
  let session = 0
  $: log = room.view.log
  $: indices = log.flatMap((m, i) =>
    (seat === -1 || m.seat === seat) && m.action.type !== 'leave' ? [i] : [],
  )
  $: scanned = indices.flatMap((i) => (decisions.has(i) ? [decisions.get(i)!] : []))
  $: points = scanned.filter((d) => needsReview(d, log[d.index]))
  $: finishes = scanned.filter((d) => d.finishing && !log[d.index].out)
  $: passes = scanned.filter((d) => log[d.index].action.type === 'pass' && d.options > 0)
  $: list =
    scope === 'attention'
      ? points
      : scope === 'finish'
        ? finishes
        : scope === 'pass'
          ? passes
          : scanned
  $: complete = scanned.length === indices.length

  function stop() {
    session++
    running = false
  }
  onDestroy(stop)
  async function run() {
    pause()
    stop()
    const token = session
    running = true
    issue = ''
    const todo = indices.filter((i) => !decisions.has(i))
    const size = room.config.settings.modules.length ? 2 : 8
    try {
      for (let first = 0; first < todo.length; first += size) {
        const group = todo.slice(first, first + size)
        const result = await call<Decision[]>('play.decisions', {
          id: room.id,
          key: secret,
          level: repertoire,
          indices: group,
        })
        if (token !== session) return
        if (result.length !== group.length || result.some((d, i) => d.index !== group[i]))
          throw new Error('手順が一致しません。対局を開き直してください。')
        const next = new Map(decisions)
        for (const row of result) next.set(row.index, row)
        decisions = next
      }
    } catch (e) {
      if (token === session) issue = (e as Error).message
    } finally {
      if (token === session) running = false
    }
  }
</script>

<details
  bind:open={opened}
  on:toggle={(e) => {
    if (e.currentTarget.open) pause()
    else stop()
  }}
>
  <summary>
    まとめて振り返る{#if scanned.length}　<span class="num">
        {scanned.length} / {indices.length}手
      </span>{/if}
  </summary>
  {#if opened}
    <div class="stack scan">
      <div class="row">
        <select
          aria-label="振り返る人"
          bind:value={seat}
          disabled={running}
          on:change={() => {
            issue = ''
            limit = 10
          }}
        >
          <option value={-1}>全員</option>
          {#each room.players as player, i}
            <option value={i}>{player.name}{room.me === i ? '（自分）' : ''}</option>
          {/each}
        </select>
        <label class="row">
          知識
          <select
            aria-label="振り返りの知識の範囲"
            value={repertoire}
            disabled={busy || running || !$online}
            on:change={(e) => chooseKnowledge(Number(e.currentTarget.value))}
          >
            {#each levels.slice(1) as title, i}<option value={i + 1}>{title}</option>{/each}
          </select>
        </label>
        {#if running}
          <button on:click={stop}>いったん止める</button>
        {:else if !complete}
          <button on:click={run} disabled={!$online}>
            {scanned.length ? '続きから調べる' : indices.length + '手を調べる'}
          </button>
        {/if}
      </div>
      {#if !indices.length}
        <small class="muted">この人の着手はありません。</small>
      {:else}
        <small class="muted">
          ドローとパスも1手です。相手の伏せ札や山札は使いません。知識を変えると調べ直せます。
        </small>
        {#if running}
          <progress aria-label="振り返りの進み具合" value={scanned.length} max={indices.length}
          ></progress>
        {/if}
        {#if scanned.length}
          <div class="spread">
            <select aria-label="振り返る手" bind:value={scope} on:change={() => (limit = 10)}>
              <option value="attention">見直し・解説　{points.length}手</option>
              <option value="finish">上がれる候補があった　{finishes.length}手</option>
              <option value="pass">候補があってパス　{passes.length}手</option>
              <option value="all">調べたすべての手　{scanned.length}手</option>
            </select>
            {#if list.length}
              <button
                class="link"
                on:click={() => go(list[Math.floor(Math.random() * list.length)].index, true)}
              >
                1問ランダムに解く
              </button>
              <button
                disabled={running}
                on:click={() =>
                  practice(
                    '局後検討で選んだ手',
                    list.map((d) => ({ id: room.id, index: d.index, key: secret })),
                  )}
              >
                この範囲を連続で復習
              </button>
            {/if}
          </div>
          {#each list.slice(0, limit) as d (d.index)}
            {@const move = log[d.index]}
            {@const change = decisionChange(history, move, d.index)}
            <div class="decision">
              <div class="spread">
                <b>{d.index + 1}手目　{room.players[move.seat].name}</b>
                <small class="tag" class:error={move.penalty}>{labelForDecision(d, move)}</small>
              </div>
              <div class="row">
                <span class="num scroll">本譜　{move.text}</span>
                {#if change}<small class="muted num">推定勝率 {change}ポイント</small>{/if}
              </div>
              {#if d.comment}<p>{d.comment}</p>{/if}
              {#if d.suggestion}<div class="scroll num">
                  候補の例　{notation(d.suggestion.action)}
                </div>{/if}
              <div class="row">
                <button class="link" on:click={() => go(d.index, false)}>直前へ</button>
                <button class="link" on:click={() => go(d.index, true)}>札を伏せて考える</button>
              </div>
            </div>
          {:else}{#if complete}
              <p class="muted">この条件で見直す手は見つかりませんでした。</p>{/if}
          {/each}
          {#if list.length > limit}<button on:click={() => (limit += 10)}>
              次の10手を表示
            </button>{/if}
        {/if}
      {/if}
      {#if issue}<p class="error" role="alert">{issue}</p>{/if}
    </div>
  {/if}
</details>

<style>
  .scan {
    margin-top: 12px;
    gap: 12px;
  }
  .scan select {
    width: auto;
    max-width: 100%;
    min-width: 0;
  }
  .decision {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 4px;
    border-top: 2px solid var(--line);
    padding-top: 12px;
  }
  .scroll {
    white-space: nowrap;
    max-width: 100%;
  }
  .decision p,
  .decision .row {
    font-size: var(--sm);
  }
  progress {
    width: 100%;
  }
</style>
