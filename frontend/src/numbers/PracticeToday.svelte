<script lang="ts">
  import { cached, me, jstDay } from '../app'
  import { due, readJournal, recommend } from './family-reviews'
  import { familyLink } from './families'
  import { arrangeHand, arrangeLink, orderHands, scoreKey, type Scores } from './arrange'
  import { drillSets, weakCards, type Review } from './drill-cards'
  import { selectRound, type RecordOfStudy } from './recall'

  let revision = 0
  function review(uid: string, today: number, _version: number) {
    const owner = uid || 'guest'
    const sets = drillSets(uid)
    const personal = sets[sets.length - 1].list
    const cards = weakCards(sets, cached<Record<string, Review>>('drill.' + owner, {}))
    const history = readJournal(cached('families.' + owner, {}))
    const revisit = Object.keys(history).filter(
      (s) => history[s].attempts && (!history[s].streak || due(history[s]) <= today),
    )
    const scores = cached<Scores>('arrange.' + owner, {})
    const hands = Array.from(new Set([...orderHands, ...personal.map(arrangeHand).filter(Boolean)]))
    const retry = hands
      .flatMap((h) =>
        [false, true].map((flip) => ({ hand: h, flip, score: scores[scoreKey(h, flip)] })),
      )
      .filter((p) => p.score?.first === false)
      .sort((a, b) => a.score.at - b.score.at)
    const decisions = selectRound('mix', cached<RecordOfStudy>('recall.' + owner, {}), true)
    const links = []
    if (cards.length)
      links.push({ name: '苦手な数', count: cards.length, href: '#/learn/drill/review' })
    if (revisit.length)
      links.push({
        name: '見直す並び',
        count: revisit.length,
        href: familyLink(recommend(revisit, history, today)),
      })
    if (retry.length)
      links.push({
        name: '並べ替え',
        count: retry.length,
        href: arrangeLink(retry[0].hand) + (retry[0].flip ? '/reverse' : ''),
      })
    if (decisions.length)
      links.push({
        name: '手札から返す',
        count: decisions.length,
        href: '#/learn/recall/mix/review',
      })
    return { links, personal: personal.length }
  }
  $: today = review($me.id, $jstDay, revision)
</script>

<svelte:window on:storage={() => revision++} />
<section class="stack">
  <div class="spread">
    <h2>数を覚える</h2>
    <a href="#/learn/drill/personal">自分の暗記リスト　{today.personal}件</a>
  </div>
  {#if today.links.length}
    <div class="panel stack">
      <h3>この端末での復習</h3>
      <div class="row">
        {#each today.links as item}
          <a class="button" href={item.href}>{item.name}　{item.count}件</a>
        {/each}
      </div>
    </div>
  {/if}
  <div class="lessons">
    <div>
      <a href="#/learn/drill">暗記練習</a>
      <p>素数か合成数かを見分けます。</p>
    </div>
    <div>
      <a href="#/learn/families">1枚ずつ変えて覚える</a>
      <p>82□などの並びをまとめて覚えます。</p>
    </div>
    <div>
      <a href="#/learn/arrange">同じ札を並べ替える</a>
      <p>手札すべてで最も強い素数を探します。</p>
    </div>
    <div>
      <a href="#/learn/recall">手札から出す練習</a>
      <p>場に返せる手を5問ずつ練習します。</p>
    </div>
  </div>
</section>

<style>
  .lessons {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 16px 24px;
  }
  .lessons a {
    font-weight: 700;
  }
  .lessons p {
    font-size: var(--sm);
  }
  @media (max-width: 767px) {
    .lessons {
      grid-template-columns: minmax(0, 1fr);
      gap: 12px;
    }
  }
</style>
