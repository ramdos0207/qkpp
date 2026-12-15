<script lang="ts" module>
  export type Summary = { moves: number; numbers: [string, string][] }
</script>

<script lang="ts">
  import { call, numberInfo, online, prefs } from '../app'
  import { spelling } from './families'

  export let name: string
  export let text: string
  export let preview: Summary | undefined = undefined
  let busy = false
  let error = ''
  let loaded: Summary | undefined
  let limit = 12
  $: summary = preview ?? loaded

  // Use the server's exact approval rules. Offline analysis of an arbitrary
  // rule set can include moves that do not count as book encounters.
  async function inspect() {
    if (summary || busy || !$online) return
    busy = true
    error = ''
    try {
      const people = await call<Record<string, Summary>>('math.preview', { text })
      if (!Object.hasOwn(people, name)) throw new Error('この席の手を確認できません。')
      loaded = people[name]
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = false
    }
  }
</script>

<details on:toggle={(e) => e.currentTarget.open && inspect()}>
  <summary>{name} の記録対象を確認{summary ? '　' + summary.numbers.length + '手' : ''}</summary>
  <div class="stack body">
    {#if summary?.numbers.length}
      <small>
        図鑑で見る数を選べます。式は左辺の札を表示します。同じ数も出した回数だけ並びます。
      </small>
      <table>
        <thead><tr><th>数</th><th>札</th></tr></thead>
        <tbody>
          {#each summary.numbers.slice(0, limit) as [n, cards]}
            <tr>
              <td>
                <button class="link number" on:click={() => numberInfo(n)}>{n}</button>
              </td>
              <td class="number">{spelling(cards, $prefs.notation === 'numbers')}</td>
            </tr>
          {/each}
        </tbody>
      </table>
      {#if summary.numbers.length > limit}
        <div>
          <button class="link" on:click={() => (limit += 24)}>
            続きを表示（残り{summary.numbers.length - limit}手）
          </button>
        </div>
      {/if}
    {:else if summary}
      <p>図鑑に入る手はありません。配札、パス、誤宣言、Xの1枚出しは含まれません。</p>
    {:else if busy}
      <p role="status">記録対象を確認しています…</p>
    {:else if !$online}
      <p class="muted">再接続後に記録対象を確認できます。</p>
    {:else}
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      <div><button on:click={inspect}>記録対象を読み込む</button></div>
    {/if}
  </div>
</details>

<style>
  .body {
    padding-top: 12px;
    gap: 8px;
  }
  table {
    table-layout: fixed;
  }
  td,
  button.number {
    overflow-wrap: anywhere;
  }
  button.number {
    display: inline;
    text-align: left;
    max-width: 100%;
  }
</style>
