<script lang="ts">
  import { onDestroy } from 'svelte'
  import { levels } from '../play/api'
  import RuleDiff from './RuleDiff.svelte'
  import { validateDraft, presetLabel, type Settings } from './types'
  import { changedAt, totals, type Series, type Outcome, type BotView } from './bot-series'
  export let settings: Settings
  export let name: string
  export let seats: number
  export let history: Series[]
  export let replay: (series: Series, run: BotView) => void
  let worker: Worker | undefined
  let seed = history[0]?.setup.seed ?? 57
  let level = history[0]?.setup.level ?? 2
  let count = history[0]?.total ?? 3
  let cap = history[0]?.cap ?? 64
  let progress = ''
  let failure = ''
  let timeout: ReturnType<typeof setTimeout>
  let open = !!history.length
  let showBefore = false
  $: latest = history[0]
  $: previous = history[1]
  $: data = showBefore && previous ? previous : latest
  $: first = latest && totals(latest)
  $: second = previous && totals(previous)
  $: stale =
    data &&
    (seats !== data.setup.seats || JSON.stringify(settings) !== JSON.stringify(data.settings))
  $: partner = showBefore ? latest : previous
  $: same =
    previous &&
    previous.setup.level === latest.setup.level &&
    previous.setup.seats === latest.setup.seats
  function stop(message = '') {
    clearTimeout(timeout)
    worker?.terminate()
    worker = undefined
    progress = message
  }
  onDestroy(() => stop())
  function fail(message: string) {
    stop()
    failure = message
  }
  function watchdog() {
    clearTimeout(timeout)
    timeout = setTimeout(
      () => fail('botの計算に時間がかかっています。強さや席数を減らして試してください。'),
      18000,
    )
  }
  function run() {
    if (worker) return
    failure = validateDraft(settings)
    if (failure) return
    if (!Number.isInteger(seed) || seed < 0 || seed > 4294967295)
      return fail('配札番号は0〜4294967295の整数を入力してください。')
    const current: Series = {
      name: name.trim() || presetLabel(settings),
      settings: structuredClone(settings),
      setup: { seed, level, seats },
      total: count,
      cap,
      games: [],
    }
    showBefore = false
    history = [current, ...history.filter((h) => h.games.length).slice(0, 1)]
    const task = new Worker(new URL('./bot-series.worker.ts', import.meta.url), { type: 'module' })
    worker = task
    progress = '配札しています。'
    task.onmessage = ({ data }) => {
      if (task !== worker) return
      watchdog()
      if (data.complete) stop()
      else if (data.failure) fail(data.failure)
      else if (data.result) history[0].games = [...history[0].games, data.result]
      else progress = data.game + ' / ' + current.total + '局　' + data.moves + '手'
    }
    task.onerror = () => fail('試し対局を開始できません。読み込み直してください。')
    watchdog()
    task.postMessage(current)
  }
  function openTable(game: Outcome, cursor: number) {
    replay(data, { ...data.setup, seed: game.seed, length: game.length, cursor })
  }
</script>

<details bind:open class="series">
  <summary>
    bot同士で試す{#if worker}　{progress}{:else if latest}　{latest.games.length}局{/if}
  </summary>
  <div class="inner stack">
    <p>
      編集中のルールで{seats}人のbotが指します。同じ配札番号で繰り返すと、前の試行と手順を比べられます。
    </p>
    <div class="row">
      <label class="field">
        最初の配札番号
        <input type="number" disabled={!!worker} min="0" max="4294967295" bind:value={seed} />
      </label>
      <label class="field">
        全席の強さ
        <select disabled={!!worker} bind:value={level}>
          {#each levels.slice(1) as value, i}<option value={i + 1}>{value}</option>{/each}
        </select>
      </label>
      <label class="field">
        対局数
        <select disabled={!!worker} bind:value={count}>
          {#each [1, 3, 5, 10] as n}<option value={n}>{n}局</option>{/each}
        </select>
      </label>
      <label class="field">
        手数の上限
        <select disabled={!!worker} bind:value={cap}>
          {#each [16, 32, 64, 128, 256] as n}<option value={n}>{n}手</option>{/each}
        </select>
      </label>
    </div>
    <div class="row">
      {#if worker}
        <button on:click={() => stop('途中で停止しました。')}>ここで止める</button>
      {:else}
        <button class="primary" on:click={run}>botだけで{count}局試す</button>
        <button
          class="link"
          on:click={() => (seed = crypto.getRandomValues(new Uint32Array(1))[0])}
        >
          配札番号を変える
        </button>
      {/if}
      <small role="status" class="num">{progress}</small>
    </div>
    <small>
      端末上で1局ずつ番号を増やし、前局の順位なしで配ります。空の場で全員のパスが2巡以上続いたらその局は打ち切ります。数手単位で確認するため、止まる位置は前後します。
    </small>
    {#if failure}<p class="error" role="alert">{failure}</p>{/if}
    {#if data}
      <div class="scroll">
        <table>
          <thead>
            <tr><th>試行</th><th>終局</th><th>平均手数</th><th>パス</th><th>誤宣言</th></tr>
          </thead>
          <tbody>
            {#each [first, second] as row, i}
              {#if row}
                <tr>
                  <th>{i ? '前回' : '今回'}</th>
                  <td>{row.finished}/{row.count}局</td><td>{row.average}</td><td>
                    {row.passes}
                  </td><td>{row.penalties}</td>
                </tr>
              {/if}
            {/each}
          </tbody>
        </table>
      </div>
      <small>
        平均は終局した局だけ、パスと誤宣言は全試行の延べ回数です。手札構成や配り方の変更では、同じ番号でも配札が変わります。
      </small>
      {#if previous}
        <details>
          <summary>前回と今回のルールを比較</summary>
          {#key previous}
            <RuleDiff
              before={previous.settings}
              after={latest.settings}
              oldLabel="前回"
              newLabel="今回"
            />
          {/key}
        </details>
        <div class="row">
          <button
            class:active={!showBefore}
            aria-pressed={!showBefore}
            on:click={() => (showBefore = false)}
          >
            今回を見る
          </button>
          <button
            class:active={showBefore}
            aria-pressed={showBefore}
            on:click={() => (showBefore = true)}
          >
            前回を見る
          </button>
        </div>
      {/if}
      <strong>
        {data.name}　{data.setup.seats}人・{levels[data.setup.level]}・上限{data.cap}手
      </strong>
      {#if stale}<small>
          この結果は現在の編集中の設定と異なります。各局は試行時点の設定で開きます。
        </small>{/if}
      <div>{totals(data).wins}</div>
      {#each data.games as g}
        {@const other = same ? partner?.games.find((t) => t.seed === g.seed) : undefined}
        {@const change = other ? changedAt(g, other) : -1}
        <article class="stack">
          <div class="spread">
            <b>配札 {g.seed}　{g.length}手</b>
            <strong class:accent={g.stop === 'won'}>
              {g.winner
                ? g.winner + 'の勝ち'
                : g.stop === 'passes'
                  ? '空の場でパスが連続'
                  : '手数の上限'}
            </strong>
          </div>
          <small class="num">
            出し札 {g.plays}回　パス {g.passes}回（最大{g.longest}連続）　ドロー {g.draws}回　誤宣言 {g.penalties}回
          </small>
          <small class="num">
            場流し {g.clear}回　革命 {g.revolution}回　追加ドロー {g.extra}枚　先手変更 {g.lead}回
          </small>
          <div class="row">
            <button disabled={!!worker} on:click={() => openTable(g, 0)}>卓で最初から見る</button>
            <button disabled={!!worker} on:click={() => openTable(g, g.length)}>
              最後の局面へ
            </button>
            {#if other}
              {#if change === -1}<small>同じ手順です。</small>
              {:else if change < Math.min(g.length, other.length)}
                <button disabled={!!worker} on:click={() => openTable(g, change)}>
                  {change + 1}手目の違いを見る
                </button>
              {:else}
                <small>{change}手目まで同じ手順です。</small>
              {/if}
            {/if}
          </div>
        </article>
      {/each}
      <small>この画面を離れると結果は消えます。オンラインの対局記録や図鑑には残りません。</small>
    {/if}
  </div>
</details>

<style>
  .inner {
    padding-block: 12px;
    gap: 12px;
  }
  .series,
  .field {
    min-width: 0;
  }
  .series {
    font-size: var(--sm);
  }
  summary {
    font-size: var(--md);
  }
  input {
    width: 148px;
  }
  table {
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  td,
  th {
    padding: 8px;
  }
  article {
    padding: 12px 0;
    border-top: 2px solid var(--line);
    gap: 8px;
  }
  article small.num {
    white-space: normal;
  }
</style>
