<script lang="ts">
  import { ArrowDown, ArrowUp, Trash2 } from 'lucide-svelte'
  import type { Prior } from './samples'
  export let history: Prior[] | undefined = undefined
  export let players: number
  let expanded = !!history?.length
  function move(i: number, to: number) {
    const rows = history?.slice() ?? []
    rows.splice(to, 0, ...rows.splice(i, 1))
    history = rows
  }
  function add() {
    const prior = history?.at(-1)
    history = [
      ...(history ?? []),
      {
        text: '',
        seat: prior ? (prior.seat + 1) % players : 1,
        clear: false,
        revolution: !!prior?.revolution,
      },
    ]
  }
  function example() {
    history = [
      { text: '3h', seat: 0, clear: false, revolution: false },
      { text: '5h', seat: 1, clear: false, revolution: false },
    ]
  }
</script>

<details bind:open={expanded}>
  <summary>直前の出し札{history?.length ? '　' + history.length + '手' : ''}</summary>
  {#if expanded}
    <div class="stack history">
      <small>
        古い順に受理された札を入れます。式は左辺だけ、Xは宣言なしです。全員のパスで場が流れたときは、その直前の出し札に「場流し」を付けます。
      </small>
      {#if history}
        {#each history as item, i}
          <div class="stack item">
            <div class="row">
              <strong>{i + 1}</strong>
              <select bind:value={item.seat} aria-label={'履歴' + (i + 1) + 'の席'}>
                {#each Array(players) as _, n}<option value={n}>席{n + 1}</option>{/each}
              </select>
              <input
                class="num"
                bind:value={item.text}
                maxlength="256"
                aria-label={'履歴' + (i + 1) + 'の札'}
                placeholder="例　7h"
              />
            </div>
            <div class="spread">
              <div class="row">
                <label class="check">
                  <input type="checkbox" bind:checked={item.clear} />場流し
                </label>
                <label class="check">
                  <input type="checkbox" bind:checked={item.revolution} />出した直後は革命中
                </label>
              </div>
              <div class="row">
                <button
                  type="button"
                  class="icon"
                  disabled={!i}
                  aria-label={'履歴' + (i + 1) + 'を上へ'}
                  on:click={() => move(i, i - 1)}
                >
                  <ArrowUp size={16} />
                </button>
                <button
                  type="button"
                  class="icon"
                  disabled={i === history.length - 1}
                  aria-label={'履歴' + (i + 1) + 'を下へ'}
                  on:click={() => move(i, i + 1)}
                >
                  <ArrowDown size={16} />
                </button>
                <button
                  type="button"
                  class="icon"
                  aria-label={'履歴' + (i + 1) + 'を外す'}
                  on:click={() => (history = history?.filter((_, j) => i !== j))}
                >
                  <Trash2 size={16} />
                </button>
              </div>
            </div>
          </div>
        {/each}
      {/if}
      <div class="row">
        <button type="button" on:click={add} disabled={(history?.length ?? 0) >= 8}>
          履歴を追加
        </button>
        {#if !history?.length}<button class="link" type="button" on:click={example}>
            例　♥3 → ♥5
          </button>{/if}
      </div>
      <small class="muted">
        現在の場・革命・手札と独立した判定用の履歴です。最大8手。試し対局では履歴を空にして始めます。
      </small>
    </div>
  {/if}
</details>

<style>
  .history {
    padding-top: 8px;
    gap: 12px;
  }
  .item {
    gap: 8px;
    border-bottom: 2px solid var(--line);
    padding-bottom: 8px;
  }
  .row {
    gap: 8px;
  }
  .num {
    min-width: 96px;
    width: 96px;
    flex: 1;
  }
  label {
    font-size: var(--sm);
  }
</style>
