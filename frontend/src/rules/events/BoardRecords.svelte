<script lang="ts">
  import type { Snippet } from 'svelte'
  import { toast } from '../../app'
  import { copyToClipboard, saveFile } from '../../browser'
  import Card from '../../Card.svelte'
  import FieldCards from './FieldCards.svelte'
  import type { EventView } from './types'

  interface Props {
    view: EventView
    numbers: boolean
    lines: string[]
    side?: Snippet
  }

  let { view, numbers, lines, side }: Props = $props()

  function downloadLog() {
    saveFile(new Blob([lines.join('\n') + '\n'], { type: 'text/plain;charset=utf-8' }), '数譜.txt')
  }
</script>

<div class="stack records">
  {#if view.field.length > 1}
    <details>
      <summary>場の履歴（直前までの{view.field.length - 1}手）</summary>
      <div class="history">
        {#each view.field.slice(0, -1).reverse() as play}
          <div>
            {#if play.seat != null}<b>{view.names[play.seat]}</b>{/if}
            <FieldCards {play} {numbers} small />
          </div>
        {/each}
      </div>
    </details>
  {/if}
  {#if view.deck.some((c) => c !== '?')}
    <details>
      <summary>山札の順番</summary>
      <div class="cards">
        {#each view.deck as card}<Card {card} size={36} />{/each}
      </div>
    </details>
  {/if}
  {#if lines.length}
    <section class="stack score">
      <h2>数譜</h2>
      <div class="num lines" role="log" aria-label="対局中の数譜">
        {#each [...lines].reverse() as line}<div>{line}</div>{/each}
      </div>
      <div class="row">
        <button
          onclick={async () => {
            if (await copyToClipboard(lines.join('\n'))) toast('数譜をコピーしました。')
            else toast('コピーできません。数譜を書き出してください。', true)
          }}
        >
          コピー
        </button>
        <button onclick={downloadLog}>書き出す</button>
      </div>
    </section>
  {/if}
  {@render side?.()}
</div>

<style>
  .cards {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    align-items: center;
  }
  .records {
    gap: 12px;
  }
  .score {
    gap: 8px;
  }
  .score h2 {
    font-size: var(--md);
  }
  .records details > :not(summary) {
    margin-top: 8px;
  }
  .records details > .cards,
  .history {
    max-height: 240px;
    overflow: auto;
  }
  .records button {
    padding: 4px 8px;
    min-height: 36px;
  }
  .lines {
    max-height: 14rem;
    overflow: auto;
    font-size: var(--sm);
    background: var(--surface);
    padding: 8px 12px;
    border-radius: var(--radius);
    white-space: nowrap;
  }
  .history {
    display: grid;
    gap: 8px;
    background: var(--surface);
    padding: 8px 12px;
    border-radius: var(--radius);
  }
  @media (max-width: 767px) {
    .records {
      grid-row: 3;
      margin-top: 8px;
    }
  }
</style>
