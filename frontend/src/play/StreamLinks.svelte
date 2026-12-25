<script module lang="ts">
  import { createContext } from 'svelte'
  import { writable, type Writable } from 'svelte/store'

  type Display = { anonymous: boolean; hideHands: boolean; recent: number }
  const [readDisplay, provideDisplay] = createContext<Writable<Display>>()
  export function setupStreamDisplay() {
    // Scope preferences to the current table, including the move from
    // the waiting room to the game. Invitation keys are never retained.
    provideDisplay(writable({ anonymous: false, hideHands: false, recent: 0 }))
  }
</script>

<script lang="ts">
  import { streamPath } from './broadcast'
  import type { Room } from './api'
  import Share from './Share.svelte'

  interface Props {
    room: Room
    accessKey: string
  }

  let { room, accessKey }: Props = $props()
  const id = $derived(room.id)
  const access = $derived(room.config.access)
  const display = readDisplay()
  const path = $derived(
    streamPath(id, accessKey, $display.anonymous, $display.hideHands, $display.recent),
  )
  const labels = $derived(
    [
      $display.anonymous && '匿名',
      $display.hideHands && '手札非表示',
      $display.recent && '直近' + $display.recent + '手',
    ].filter(Boolean),
  )
</script>

<details>
  <summary>
    観戦・配信リンク
    {#if labels.length}<small class="accent">配信　{labels.join('・')}</small>{/if}
  </summary>
  <div class="links stack">
    {#if accessKey}
      <small class="warning"> 招待キーを含むため、配信にURLを映さないでください。 </small>
    {/if}
    <Share path={'/watch/' + id + (accessKey ? '/' + accessKey : '')} label="観戦リンク" />
    <hr />
    <h3>配信用画面の表示</h3>
    <label class="check">
      <input type="checkbox" bind:checked={$display.anonymous} />名前とアイコンを伏せる
    </label>
    <label class="check">
      <input type="checkbox" bind:checked={$display.hideHands} />公開された手札を隠す
    </label>
    {#if room.config.ranked || room.tournament}
      <small>名前か手札を隠すと、チャットも配信画面から消えます。</small>
    {/if}
    <label class="field">
      配信に載せる数譜
      <select bind:value={$display.recent}>
        <option value={0}>表示しない</option>
        <option value={3}>直近3手</option>
        <option value={5}>直近5手</option>
      </select>
    </label>
    <Share {path} label="配信用リンク" />
    <a href={'#' + path} target="_blank" rel="noopener">配信用画面を開く</a>
  </div>
</details>

<style>
  summary small {
    display: block;
    margin-top: 4px;
  }
  .links {
    margin-top: 12px;
    gap: 8px;
  }
  h3 {
    font-size: var(--md);
  }
</style>
