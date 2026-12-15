<script lang="ts">
  import { me, route, numberInfo, dateText, toast } from '../app'
  import { query } from '../query'
  import { presets } from '../rules/types'
  import Book from './Book.svelte'
  import { certificate } from '../certificate'
  const tabs = [
    ['book', '図鑑'],
    ['sky', '夜空'],
    ['numbers', '成績・戦術'],
    ['leaders', 'ランキング'],
    ['awards', '実績'],
    ['certificate', '段級位'],
  ]
  let scope = 'me'
  let people = 0
  let preset = ''
  let rankedPreset = 'standard'
  let rankedSize = 2
  let board = 'ratings'
  const boards = [
    ['ratings', 'レーティング'],
    ['largest', '最大素数'],
    ['counts', '出会った種類数'],
    ['puzzles', '詰め問題'],
  ]
  $: page = $route[1] || 'book'
  $: owner = $route[2] || ''
  $: summary = query('stats.numbers', { scope, people, preset }, page === 'numbers')
  $: leaders = query('stats.leaders', { key: rankedPreset + ':' + rankedSize }, page === 'leaders')
  $: awards = query<any[]>('stats.awards', {}, page === 'awards')
  $: profile = query('stats.profile', {}, page === 'certificate')
  const percent = (n: number, d: number) => (d ? ((100 * n) / d).toFixed(1) + '%' : '—')
  async function print() {
    try {
      await certificate(
        '免状',
        $me.name,
        $profile.data.rank,
        '素数大富豪',
        new Date().toLocaleDateString('ja-JP', { dateStyle: 'long' }),
      )
    } catch (e) {
      toast((e as Error).message, true)
    }
  }
</script>

<div class="page">
  <div class="spread">
    <h1>統計</h1>
    <a href="#/history">対局履歴</a>
  </div>
  <nav class="tabs" aria-label="統計">
    {#each tabs as [slug, label]}
      <a
        class:active={slug === page}
        href={'#/stats/' + slug + (owner && ['book', 'sky'].includes(slug) ? '/' + owner : '')}
      >
        {label}
      </a>
    {/each}
  </nav>
  {#if ['book', 'sky'].includes(page)}
    <Book sky={page === 'sky'} />
  {:else if page === 'numbers'}
    <div class="row">
      <select aria-label="集計範囲" bind:value={scope}>
        <option value="me">自分</option><option value="all">サイト全体</option>
      </select>
      <select aria-label="プリセット" bind:value={preset}>
        <option value="">すべてのルール</option>
        {#each Object.entries(presets) as [key, name]}<option value={key}>{name}</option>{/each}
      </select>
      <label class="row">
        人数 <input aria-label="絞り込む人数" type="number" bind:value={people} min="0" />
        <small class="muted">0で全員</small>
      </label>
    </div>
    {#if $summary.data}
      {@const s = $summary.data}
      <div class="panel row">
        <h2>{s.games}局</h2>
        {#if scope === 'me'}<span>{s.wins}勝 ・ 勝率 {percent(s.wins, s.games)}</span>{/if}
      </div>
      <h2>戦術エクスプローラー</h2>
      <small class="muted">
        指定の枚数で1回以上出した対局での勝率です。同じ対局で同じ枚数を何度出しても、1人につき1局と数えます。
      </small>
      <div class="scroll">
        <table>
          <thead><tr><th>枚数</th><th>対局数</th><th>勝率</th><th>誤宣言 / 試行</th></tr></thead>
          <tbody>
            {#each Object.entries(s.tactic as Record<string, number[]>) as [n, t]}
              <tr>
                <td>{n}枚</td><td>{t[0]}</td><td>
                  <div class="row">
                    <progress value={t[1]} max={Math.max(1, t[0])}></progress>{percent(t[1], t[0])}
                  </div>
                </td><td>{t[3]} / {t[2]}</td>
              </tr>
            {:else}<tr><td colspan="4" class="empty">該当する対局はありません。</td></tr>{/each}
          </tbody>
        </table>
      </div>
      <div class="lists">
        {#each ['よく出す素数', 'よく出す合成数', '誤宣言しやすい数'] as label, i}
          <section class="stack">
            <h2>{label}</h2>
            {#each s.lists[i] as row}
              <div class="spread">
                <button class="link number" on:click={() => numberInfo(row[0])}>
                  {row[0]}
                </button><small>{row[1]}回</small>
              </div>
            {:else}<p class="muted">記録はありません。</p>{/each}
          </section>
        {/each}
      </div>
    {/if}
  {:else if page === 'leaders'}
    <div class="row">
      <select bind:value={board} aria-label="ランキングの種類">
        {#each boards as [key, label]}<option value={key}>{label}</option>{/each}
      </select>
      {#if board === 'ratings'}
        <select aria-label="レートのルール" bind:value={rankedPreset}>
          {#each Object.entries(presets) as [key, label]}<option value={key}>{label}</option>{/each}
        </select>
        <label class="row"><input type="number" min="2" bind:value={rankedSize} />人戦</label>
      {/if}
    </div>
    <table>
      <thead>
        <tr>
          <th>順位</th><th>プレイヤー</th><th>
            {board === 'largest' ? '最大素数' : board === 'counts' ? '種類数' : 'レート'}
          </th>{#if board === 'puzzles'}<th>正解数</th>{/if}
        </tr>
      </thead>
      <tbody>
        {#each $leaders.data?.[board] || [] as row, i}
          {@const person = board === 'puzzles' ? row : row[1]}
          <tr>
            <td>{i + 1}</td><td><a href={'#/user/' + person.handle}>{person.name}</a></td>
            {#if board === 'puzzles'}<td>{Math.round(row.rating)}</td><td>{row.solved}</td>
            {:else if board === 'largest'}<td>
                <button class="link number" on:click={() => numberInfo(row[0])}>{row[0]}</button>
              </td>
            {:else}<td>{row[0]}</td>{/if}
          </tr>
        {:else}<tr><td colspan="4" class="empty">記録はまだありません。</td></tr>{/each}
      </tbody>
    </table>
  {:else if page === 'awards'}
    <div class="spread">
      <h2>実績　{$awards.data?.filter((a) => a.at).length || 0} / {$awards.data?.length || 0}</h2>
      {#if $me.guest}<a href="#/user/register">登録して実績を記録</a>{/if}
    </div>
    <div class="lists">
      {#each $awards.data || [] as badge}
        <div class="panel stack">
          <h3 class:accent={badge.at}>{badge.name}</h3>
          <p>{badge.description}</p>
          <div class="spread">
            {#if badge.at}<b class="accent">獲得済み</b>{:else}<small class="muted">
                未獲得
              </small>{/if}
            <small class="muted">取得率 {percent(badge.count, badge.total)}</small>
          </div>
          {#if badge.at}<small class="muted">{dateText(badge.at)}</small>{/if}
        </div>
      {/each}
    </div>
  {:else if page === 'certificate' && $profile.data}
    <div class="panel spread">
      <div>
        <small>現在の段級位</small>
        <h2>{$profile.data.rank}</h2>
      </div>
      {#if $profile.data.rank !== '未認定'}
        <button class="primary" on:click={print}>免状をPDFで保存</button>
      {:else}<a href="#/play">レート戦を探す</a>{/if}
    </div>
    <p>
      同じ公式プリセット・人数のレート戦を5局以上指すと、対象区分の最高レートで段級位が決まります。
    </p>
    <div class="scroll">
      <table>
        <thead><tr><th>レート</th><th>段級位</th></tr></thead>
        <tbody>
          <tr><td>1599以下</td><td>1級から10級まで、100下がるごとに1級ずつ下がります。</td></tr>
          <tr><td>1600以上</td><td>1段から10段まで、100上がるごとに1段ずつ上がります。</td></tr>
        </tbody>
      </table>
    </div>
  {/if}
</div>

<style>
  select {
    width: auto;
  }
  input[type='number'] {
    width: 88px;
  }
  progress {
    width: min(120px, 16vw);
    accent-color: var(--accent);
    height: 12px;
  }
  .lists {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(264px, 100%), 1fr));
    gap: 24px;
  }
  .number {
    word-break: break-all;
    text-align: left;
  }
  .panel.stack {
    justify-content: space-between;
    gap: 8px;
  }
</style>
