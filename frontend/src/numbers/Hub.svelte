<script lang="ts">
  import { me, online, jstDay, cached, call, remember, route, toast } from '../app'
  import { soloLabel } from '../play/bots'
  import { quickBot, botLevels } from '../play/api'
  import { type Catalog, raceModes, racePenalties, raceRules, startRace } from './learn'
  import { learnCards } from '../destinations'
  import PageCards from '../PageCards.svelte'

  let catalog = $state<Catalog>()
  let level = $state(cached('level', 2))
  let busy = $state(false)
  let error = $state('')
  const daily = $derived(catalog?.items.find((p) => p.id === catalog?.today))
  async function load(_day: number) {
    try {
      catalog = await call('learn.catalog', { dailyOnly: true })
      error = ''
    } catch (e) {
      error = (e as Error).message
    }
  }
  $effect(() => {
    if ($online && $route[1] !== 'solo') void load($jstDay)
  })
  async function bot() {
    busy = true
    remember('level', level)
    try {
      await quickBot(level)
    } catch (e) {
      toast((e as Error).message, true)
    } finally {
      busy = false
    }
  }
</script>

{#if $route[1] !== 'solo'}
  <div class="spread">
    <h1>今日の学習</h1>
    {#if catalog}
      <small class="row">
        <span>詰めの正解　{catalog.solved}問</span>
        <span>自分のレート　{catalog.rating}</span>
      </small>
    {/if}
  </div>
  <PageCards label="学習" pages={learnCards} />
  <div class="columns">
    <div class="panel stack">
      <h2>今日の詰め</h2>
      {#if daily}
        <strong class="title">{daily.title}</strong>
        <p>問題レート　{daily.rating}　{daily.solved ? '正解済み' : ''}</p>
        <div><a class="button primary" href={'#/learn/puzzles/' + daily.id}>問題を開く</a></div>
      {:else if error}<p>{error}</p>
      {:else}<p>問題を読み込んでいます。</p>{/if}
    </div>
    <div class="panel stack">
      <h2>デイリーチャレンジ</h2>
      <strong class="title">今日の11枚</strong>
      <p>同じ手札で、出し切る速さを競います。</p>
      <div><a class="button" href="#/learn/daily">挑戦する</a></div>
    </div>
  </div>
{:else}
  <section class="stack">
    <h2>botと対局</h2>
    <div class="panel stack">
      <p>標準ルールの2人戦（{soloLabel($me.guest)}）です。出した数は対局の記録として残ります。</p>
      <div class="row bot">
        <label class="field">
          相手の強さ
          <select bind:value={level}>
            {#each botLevels() as name, i}<option value={i + 1}>{name}</option>{/each}
          </select>
        </label>
        <button class="primary" onclick={bot} disabled={busy}>対局開始</button>
      </div>
    </div>
  </section>
  <section class="stack">
    <h2>手札を出し切る練習</h2>
    <p>{raceRules}<br />{racePenalties}</p>
    <div class="columns">
      {#each raceModes as mode}
        <section class="panel stack">
          <h3>{mode.name}</h3>
          <p>{mode.deal}</p>
          <div class="row actions">
            <button
              aria-label={mode.name + 'を開始'}
              disabled={busy || !$online}
              onclick={() => startRace(mode.path)}
            >
              開始
            </button>
            <a href={'#/learn/' + mode.path}>{mode.ranking}</a>
          </div>
        </section>
      {/each}
    </div>
  </section>
{/if}

<style>
  .columns {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 24px;
  }
  .title {
    font-size: var(--xl);
  }
  .field {
    min-width: 144px;
  }
  .bot {
    align-items: end;
  }
  .actions {
    margin-top: auto;
    gap: 16px;
  }
  @media (max-width: 767px) {
    .columns {
      grid-template-columns: minmax(0, 1fr);
      gap: 16px;
    }
  }
</style>
