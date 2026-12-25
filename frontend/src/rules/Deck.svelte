<script lang="ts">
  import { Minus, Plus } from '@lucide/svelte'
  import { cardList, type Settings } from './types'

  interface Props {
    config: Settings
  }

  let { config = $bindable() }: Props = $props()
  const labels = Array.from('A23456789TJQKX')

  let warning = $state('')
  const ranks = $derived(cardList(config.deck))
  const counts = $derived(
    labels.map((_, i) =>
      i === 13 && !ranks.includes(14)
        ? config.jokers || 0
        : ranks.filter((v) => v === i + 1).length,
    ),
  )
  const total = $derived(counts.reduce((sum, n) => sum + n, 0))

  function update(next: number[]) {
    const sum = next.reduce((s, n) => s + n, 0)
    if (!sum || sum > 216 || next.some((n) => !Number.isInteger(n) || n < 0)) {
      warning = '1組の合計が1〜216枚になるように枚数を調整してください。'
      return false
    }
    const jokers = next[13]
    const explicit = sum === jokers || jokers > 54
    const entries = next
      .map((n, i) => (n > 0 && (i < 13 || explicit) ? n + '*' + labels[i] : ''))
      .filter(Boolean)
    config = { ...config, deck: entries.join(','), jokers: explicit ? 0 : jokers }
    warning = ''
    return true
  }
  function change(i: number, n: number) {
    return update(counts.map((value, index) => (i === index ? n : value)))
  }
</script>

<div class="stack edit">
  <div class="row">
    <h4>札ごとの枚数</h4>
    {#if ranks.length}<span class="tag num">1組 {total}枚</span>{/if}
  </div>
  <div class="shortcuts">
    <button type="button" onclick={() => update([...Array(13).fill(4), 2])}>標準の54枚</button>
    <button type="button" onclick={() => update(labels.map((_, i) => (i % 2 ? 2 : 4)))}>
      偶数札を半分に
    </button>
    <button type="button" onclick={() => update(labels.map((_, i) => (i < 9 ? 4 : 0)))}>
      A〜9だけ
    </button>
    <button type="button" onclick={() => update(labels.map((_, i) => (i < 13 ? 4 : 0)))}>
      Xなしの52枚
    </button>
  </div>
  {#if ranks.length}
    <div class="ranks">
      {#each labels as rank, i}
        <div class="entry">
          <b>{rank}</b>
          <button
            type="button"
            class="icon"
            aria-label={rank + 'を1枚減らす'}
            disabled={counts[i] <= 0 || total <= 1}
            onclick={() => change(i, counts[i] - 1)}
          >
            <Minus size={16} />
          </button>
          <input
            class="num"
            type="number"
            min="0"
            max="216"
            step="1"
            inputmode="numeric"
            value={counts[i]}
            aria-label={rank + 'の枚数'}
            onchange={(e) => {
              if (!change(i, e.currentTarget.valueAsNumber))
                e.currentTarget.value = String(counts[i])
            }}
          />
          <button
            type="button"
            class="icon"
            aria-label={rank + 'を1枚増やす'}
            disabled={total >= 216}
            onclick={() => change(i, counts[i] + 1)}
          >
            <Plus size={16} />
          </button>
        </div>
      {/each}
    </div>
    <small class="muted">
      同じ札のスートはスペード、ハート、ダイヤ、クラブの順に割り当てます。
    </small>
  {:else}
    <small>札のリストを直すか、上の組から選んでください。</small>
  {/if}
  {#if warning}<small class="error" role="alert">{warning}</small>{/if}
</div>

<style>
  .edit {
    gap: 8px;
  }
  h4 {
    margin: 0;
    font-size: var(--sm);
  }
  button {
    padding-inline: 8px;
  }
  .shortcuts {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 8rem), 1fr));
    gap: 8px;
  }
  .ranks {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 9rem), 1fr));
    gap: 4px 8px;
  }
  .entry {
    display: grid;
    grid-template-columns: 1em minmax(0, 1fr) minmax(0, 1.2fr) minmax(0, 1fr);
    align-items: center;
    gap: 4px;
    text-align: center;
  }
  .entry button {
    width: 100%;
    padding-inline: 4px;
  }
  input[type='number'] {
    padding: 4px;
    text-align: center;
    appearance: textfield;
  }
  input::-webkit-inner-spin-button,
  input::-webkit-outer-spin-button {
    -webkit-appearance: none;
    margin: 0;
  }
</style>
