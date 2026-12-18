<script lang="ts">
  import { cardsOnly } from './mode'
  import { hasRule } from '../rules/types'
  import type { Active } from './api'
  import { positions, searchTerms, type MoveFilter } from './replay'
  import { extraDrawLabel } from './draft'

  export let room: Active
  export let index: number
  export let flagged: Set<number>
  export let seek: (i: number) => void
  export let pause: () => void

  let seat = room.me ?? -1
  let filter: MoveFilter = 'all'
  let query = ''
  let terms: string[] | undefined
  $: extra = room.view.log.some((move) => move.drawTo != null)
  $: lead = room.view.log.some((move) => move.leadTo != null)
  $: if (query && !terms) terms = searchTerms(room)
  $: choices = positions(room.view.log, seat, filter, flagged, room.practice, query, terms)
  $: previous = choices.filter((i) => i < index).at(-1)
  $: next = choices.find((i) => i > index)
</script>

<section class="stack search" aria-labelledby="search-heading" on:focusin={pause}>
  <h3 id="search-heading">プレイヤーや手の種類で探す</h3>
  <div class="row">
    <select bind:value={seat} aria-label="操作した人">
      <option value={-1}>全員</option>
      {#each room.players as p, i}
        <option value={i}>{p.name}{i === room.me ? '（自分）' : ''}</option>
      {/each}
    </select>
    <select bind:value={filter} aria-label="手の種類">
      <option value="all">すべての手</option>
      <option value="play">札を出した手</option>
      {#if !cardsOnly(room.config.settings) && hasRule(room.config.settings, 'factors')}
        <option value="factor">合成数出し</option>
      {/if}
      <option value="joker">Xを使った手</option>
      {#if hasRule(room.config.settings, 'draw')}<option value="draw">ドロー</option>{/if}
      {#if extra}<option value="extra">追加ドローを発動した手</option>{/if}
      {#if lead}<option value="lead">次の場の先手が変わった手</option>{/if}
      <option value="pass">パス・時間切れ</option>
      <option value="penalty">誤宣言</option>
      <option value="flag">見直し・誤宣言・時間切れ</option>
      <option value="effect">場流し・革命</option>
      <option value="out">上がり</option>
    </select>
    <input
      type="search"
      aria-label="数や数譜で絞り込み"
      placeholder={cardsOnly(room.config.settings) ? '数譜で探す' : '数や数譜で探す　例 1213、QK'}
      bind:value={query}
      maxlength="256"
      autocomplete="off"
      spellcheck="false"
    />
  </div>
  {#if choices.length}
    <select
      aria-label="該当する手の直前へ移動"
      value={choices.includes(index) ? index : -1}
      on:change={(e) => seek(Number(e.currentTarget.value))}
    >
      <option value={-1} disabled>手を選んで直前へ移動</option>
      {#each choices as i}
        {@const move = room.view.log[i]}
        <option value={i}>
          {i + 1}手目　{room.players[move.seat].name}　{move.text}{move.drawTo != null
            ? '　' + extraDrawLabel(move)
            : ''}{move.leadTo != null ? '　次の場は席' + (move.leadTo + 1) + 'から' : ''}
        </option>
      {/each}
    </select>
  {/if}
  <div class="row">
    <button
      disabled={previous === undefined}
      on:click={() => previous !== undefined && seek(previous)}
    >
      前の該当手
    </button>
    <button disabled={next === undefined} on:click={() => next !== undefined && seek(next)}>
      次の該当手
    </button>
    <small role="status" class="muted">
      {choices.length
        ? (choices.includes(index) ? choices.indexOf(index) + 1 + ' / ' : '') +
          choices.length +
          '件'
        : '該当する手はありません。'}
    </small>
  </div>
  {#if filter === 'flag'}
    <small class="muted">
      誤宣言・時間切れに加え、個別またはまとめて調べた局面の「見直したい手」を含みます。
    </small>
  {/if}
</section>

<style>
  .search {
    gap: 8px;
  }
  select {
    font-size: var(--sm);
  }
  .row select {
    flex: 1 1 144px;
  }
  input {
    flex: 1 0 100%;
  }
</style>
