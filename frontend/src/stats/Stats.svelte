<script lang="ts">
  import { me, route, numberInfo, dateText, toast } from '../app'
  import { query } from '../query'
  import { presets } from '../rules/types'
  import { percent, ratingGroups } from './model'
  import Leads from './Leads.svelte'
  import Replies from './Replies.svelte'
  import { strategyLink } from './find'
  import Book from './Book.svelte'
  import { certificate } from '../certificate'
  import { statsTabs } from '../destinations'
  let scope = 'me'
  let people = 0
  let preset = ''
  let matchType = ''
  let days = 0
  let onsite = false
  let imports = false
  const views = ['空の場に出す', '札のある場に出す', '枚数別', '戦術別']
  let view = views[0]
  let side = 'all'
  let timing = 'all'
  let first = -1
  let leadSize = 0
  let replySize = 0
  $: strategyView = view === '戦術別'
  const labels: Record<string, string> = {
    cut57: '57で場を流す',
    revolution: '1729で革命',
    joker: 'ジョーカー使用',
    factors: '合成数出し',
    afterDraw: '引いてから出す',
    long: '5枚以上の出し方',
    faces: 'T・J・Q・Kだけで2枚以上',
    out: '上がり',
  }
  let rankedPreset = 'standard'
  let rankedGroup = '2'
  let board = 'ratings'
  const boards = [
    ['ratings', 'レート'],
    ['largest', '最大素数'],
    ['counts', '実戦で出した素数の種類数'],
    ['puzzles', '詰め問題'],
  ]
  $: page =
    $route[1] === 'pairs' || statsTabs.some(([slug]) => slug === $route[1]) ? $route[1] : 'book'
  $: owner = $route[2] || ''
  $: canInclude = scope === 'me' && !people && !preset && !matchType
  $: filters = { scope, people, preset, matchType, days }
  $: summary = query(
    'stats.numbers',
    {
      ...filters,
      onsite: canInclude && onsite,
      imports: canInclude && imports,
    },
    page === 'numbers',
  )
  $: leaders = query('stats.leaders', { key: rankedPreset + ':' + rankedGroup }, page === 'leaders')
  $: awards = query<any[]>('stats.awards', {}, page === 'awards')
  $: profile = query('stats.profile', {}, page === 'certificate')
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

<div class="page" class:night={page === 'sky'}>
  <div class="spread">
    <h1>統計</h1>
    {#if page !== 'sky'}<a href="#/history">対局履歴</a>{/if}
  </div>
  <nav class="tabs" aria-label="統計">
    {#each statsTabs as [slug, label]}
      <a
        class:active={slug === page || (slug === 'book' && page === 'pairs')}
        href={'#/stats/' + slug + (owner && ['book', 'sky'].includes(slug) ? '/' + owner : '')}
      >
        {label}
      </a>
    {/each}
  </nav>
  {#if ['book', 'sky', 'pairs'].includes(page)}
    <Book sky={page === 'sky'} pairs={page === 'pairs'} />
  {:else if page === 'numbers'}
    <div class="row">
      <select aria-label="集計範囲" bind:value={scope}>
        <option value="me">自分</option><option value="all">サイト全体</option>
      </select>
      <select aria-label="集計期間" bind:value={days}>
        <option value={0}>全期間</option><option value={7}>直近7日間</option>
        <option value={30}>直近30日間</option><option value={365}>直近365日間</option>
      </select>
      <select aria-label="対局の種類" bind:value={matchType}>
        <option value="">すべての対局</option><option value="human">対人のみ</option>
        <option value="bot">botを含む</option><option value="rated">レート戦</option>
        <option value="casual">非レート戦</option>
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
    {#if $summary.error}<p class="error">{$summary.error}</p>
    {:else if $summary.data}
      {@const s = $summary.data}
      <section class="stack" aria-label="戦術エクスプローラー">
        <div class="spread">
          <h2>戦術エクスプローラー</h2>
          <div class="row number">
            <strong>{s.games}局</strong>
            {#if scope === 'me'}<span>{s.wins}勝 ・ 勝率 {percent(s.wins, s.games)}</span>{/if}
          </div>
        </div>
        <div class="tabs" role="group" aria-label="戦術の集計方法">
          {#each views as label}
            <button
              class:active={view === label}
              aria-pressed={view === label}
              on:click={() => (view = label)}
            >
              {label}
            </button>
          {/each}
        </div>
        {#if view === '空の場に出す'}
          <Leads rows={s.leads} bind:side bind:timing bind:first bind:selected={leadSize} />
        {:else if view === '札のある場に出す'}
          <Replies rows={s.replySizes} {filters} bind:size={replySize} />
        {:else}
          <small class="muted">
            オンライン対局で{strategyView
              ? 'その戦術を使った'
              : '指定の枚数で出した'}人の勝率です。同じ局で何度成功しても1人につき1局と数えます。bot自身の手は除きます。
          </small>
          <div class="scroll">
            <table>
              <thead>
                <tr>
                  <th>{strategyView ? '戦術' : '枚数'}</th><th>対局数</th><th>勝率</th><th>
                    {strategyView ? '回数' : '誤宣言 / 試行'}
                  </th>
                </tr>
              </thead>
              <tbody>
                {#each Object.entries((strategyView ? (s.strategy ?? {}) : s.tactic) as Record<string, number[]>) as [n, t]}
                  <tr>
                    <td>
                      {#if scope === 'me' && t[0]}
                        <a
                          href={strategyLink(n, strategyView, preset, people, matchType, days)}
                          title="この戦術を使った局面を探す"
                        >
                          {strategyView ? labels[n] : n + '枚'}
                        </a>
                      {:else}{strategyView ? labels[n] : n + '枚'}{/if}
                    </td><td>{t[0]}</td><td>
                      <div class="row">
                        <progress value={t[1]} max={Math.max(1, t[0])}></progress>{percent(
                          t[1],
                          t[0],
                        )}
                      </div>
                    </td><td>{strategyView ? t[2] : t[3] + ' / ' + t[2]}</td>
                  </tr>
                {:else}<tr><td colspan="4" class="empty">該当する対局はありません。</td></tr>{/each}
              </tbody>
            </table>
          </div>
        {/if}
      </section>
      {#if scope === 'me' && !$me.guest}
        <fieldset class="stack">
          <legend>出現頻度に含める記録</legend>
          {#if canInclude}
            <div class="row">
              <label class="check">
                <input type="checkbox" bind:checked={onsite} />承認済みの対面記録
              </label>
              <label class="check">
                <input type="checkbox" bind:checked={imports} />自己申告の数譜
              </label>
            </div>
            <small class="muted">
              対面{s.supplemental?.[0] || 0}手、自己申告{s.supplemental?.[1] ||
                0}手を含みます。対局数や勝率、実戦で出した素数の種類数には影響しません。
            </small>
          {:else}
            <small class="muted">
              対面や自己申告を含めるには、対局の種類・ルール・人数の絞り込みを解除してください。
            </small>
          {/if}
        </fieldset>
      {/if}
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
        <select aria-label="レート区分" bind:value={rankedGroup}>
          {#each Object.entries(ratingGroups) as [key, label]}<option value={key}>
              {label}
            </option>{/each}
        </select>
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
    <p>
      対象は公式の素数大富豪、素数大富豪（初心者向け）、合成数大富豪、半素数大富豪です。
      ルールを調整した対局やbot戦も含みます。
    </p>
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
      公式プリセットごとに「2人戦」と「3人以上」でレートを分けます。5局以上指した区分のうち、最も高いレートで段級位が決まります。
    </p>
    <div class="scroll">
      <table>
        <thead><tr><th>レート</th><th>段級位</th></tr></thead>
        <tbody>
          <tr><td>1499以下</td><td>1級から10級まで、100点下がるごとに1級ずつ下がります。</td></tr>
          <tr><td>1500以上</td><td>初段から10段まで、100点上がるごとに1段ずつ上がります。</td></tr>
        </tbody>
      </table>
    </div>
  {/if}
</div>

<style>
  .night {
    gap: 12px;
  }
  @media (max-width: 767px) {
    section .tabs {
      display: grid;
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
    section .tabs button {
      padding-inline: 0;
    }
    .night .tabs {
      column-gap: 12px;
    }
    .night .tabs a {
      padding-inline: 0;
    }
  }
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
  button.number {
    word-break: break-all;
    text-align: left;
  }
  .panel.stack {
    justify-content: space-between;
    gap: 8px;
  }
</style>
