<script lang="ts">
  import { me, online, jstDay, cached, call, remember, route, toast } from '../app'
  import { quickBot, levels } from '../play/api'
  import type { Catalog } from './learn'
  import Card from '../Card.svelte'
  import { due, schedule } from '../revisit/schedule'
  import PracticeToday from './PracticeToday.svelte'

  $: dueCount = due(schedule($me.id), $jstDay).length
  let catalog: Catalog | undefined
  let level = cached('level', 2)
  let busy = false
  let error = ''
  $: daily = catalog?.items.find((p) => p.id === catalog?.today)
  $: marked = catalog?.recent.reduce((n, r) => n + r.marked, 0)
  async function load(_day: number) {
    try {
      catalog = await call('learn.catalog')
      error = ''
    } catch (e) {
      error = (e as Error).message
    }
  }
  $: if ($online) void load($jstDay)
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
    <h2>今日の学習</h2>
    {#if catalog}<small>詰めの正解　{catalog.solved}問　問題レート　{catalog.rating}</small>{/if}
  </div>
  <div class="columns">
    <div class="panel stack">
      <h3>今日の詰め</h3>
      {#if daily}
        <strong class="title">{daily.title}</strong>
        <p>問題レート　{daily.rating}　{daily.solved ? '正解済み' : ''}</p>
        <div><a class="button primary" href={'#/learn/puzzles/' + daily.id}>問題を開く</a></div>
      {:else if error}<p>{error}</p>
      {:else}<p>問題を読み込んでいます。</p>{/if}
    </div>
    <div class="panel stack">
      <h3>デイリーチャレンジ</h3>
      <strong class="title">今日の11枚</strong>
      <p>同じ手札で、出し切る速さを競います。</p>
      <div><a class="button" href="#/learn/daily">挑戦する</a></div>
    </div>
  </div>
  <div class="columns">
    <section class="stack">
      <h2>はじめての素数大富豪</h2>
      <div class="row">
        <Card card="Qh" size={52} /><Card card="Ks" size={52} /><strong class="title num">
          = 1213
        </strong>
      </div>
      <p>絵札の使い方や合成数出しを10問で体験できます。</p>
      <div class="row">
        <a href="#/learn/tutorial">遊び方を学ぶ</a>
        <a href="#/learn/compose">ルールを組む練習</a>
      </div>
    </section>
    <section class="stack">
      <h2>局面から学ぶ</h2>
      <p>
        相手の手札や山札を見て、勝ち筋を探しましょう。自分の考えた局面を検証して作品として公開できます。
      </p>
      <div class="row">
        <a href="#/learn/puzzles">問題を探す</a>
        <a href="#/learn/review">復習{marked ? '　' + marked + '手' : ''}</a>
        <a href="#/learn/plan">組み切り</a>
        <a href="#/learn/revisit">実戦の復習{dueCount ? '　今日 ' + dueCount + '手' : ''}</a>
        <a href="#/learn/editor">局面エディタ</a>
        <a href="#/math/import">数譜から検討</a>
      </div>
    </section>
  </div>
  <PracticeToday />
{:else}
  <section class="stack">
    <h2>botと対局</h2>
    <div class="panel stack">
      <p>標準ルールの2人戦です。出した数は対局の記録として残ります。</p>
      <div class="row">
        <label class="field">
          相手の強さ
          <select bind:value={level}>
            {#each levels.slice(1) as name, i}<option value={i + 1}>{name}</option>{/each}
          </select>
        </label>
        <button class="primary" on:click={bot} disabled={busy}>対局開始</button>
      </div>
    </div>
  </section>
  <div class="columns">
    <div class="stack">
      <h2>手札をすべて使う練習</h2>
      <a href="#/learn/plan">組み切りの練習</a>
      <a href="#/learn/time">タイムアタック</a>
      <a href="#/learn/daily">デイリーチャレンジ</a>
    </div>
    <div class="stack">
      <h2>知っている素数を増やす</h2>
      <a href="#/learn/drill">暗記練習</a>
      <a href="#/stats/goals">図鑑から覚えたい数を選ぶ</a>
      <a href="#/learn/families">1枚ずつ変えて覚える</a>
      <a href="#/learn/arrange">同じ札を並べ替える</a>
      <a href="#/learn/recall">手札から出す練習</a>
      <a href="#/learn/editor">局面から指し直す</a>
      <a href="#/learn/revisit">実戦の復習</a>
    </div>
  </div>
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
  .panel .row {
    align-items: end;
  }
  @media (max-width: 767px) {
    .columns {
      grid-template-columns: minmax(0, 1fr);
      gap: 16px;
    }
  }
</style>
