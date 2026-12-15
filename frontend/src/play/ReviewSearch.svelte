<script lang="ts">
  import type { Active } from './api'
  import { positions, type MoveFilter } from './replay'

  export let room: Active
  export let index: number
  export let flagged: Set<number>
  export let seek: (i: number) => void
  export let pause: () => void

  let seat = room.me ?? -1
  let filter: MoveFilter = 'all'
  let open = false
  $: choices = open ? positions(room.view.log, seat, filter, flagged) : []
  $: previous = choices.filter((i) => i < index).at(-1)
  $: next = choices.find((i) => i > index)
</script>

<details
  bind:open
  on:toggle={(e) => {
    if (e.currentTarget.open) pause()
  }}
>
  <summary>プレイヤーや手の種類で探す</summary>
  {#if open}
    <div class="row choices">
      <select bind:value={seat} aria-label="操作した人">
        <option value={-1}>全員</option>
        {#each room.players as p, i}
          <option value={i}>{p.name}{i === room.me ? '（自分）' : ''}</option>
        {/each}
      </select>
      <select bind:value={filter} aria-label="手の種類">
        <option value="all">すべての手</option>
        <option value="play">札を出した手</option>
        <option value="flag">見直し・誤宣言・時間切れ</option>
        <option value="effect">場流し・革命</option>
        <option value="out">上がり</option>
      </select>
    </div>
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
        {choices.length ? choices.length + '件' : '該当する手はありません。'}
      </small>
    </div>
    {#if filter === 'flag'}
      <small class="muted">誤宣言・時間切れに加え、開いた局面の「見直したい手」を含みます。</small>
    {/if}
  {/if}
</details>

<style>
  details {
    font-size: var(--sm);
  }
  .choices {
    margin-block: 8px;
  }
  select {
    flex: 1 1 200px;
    min-width: 0;
    font-size: var(--sm);
  }
</style>
