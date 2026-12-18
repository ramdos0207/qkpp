<script lang="ts">
  import type { Action, Candidate, Review, Settings } from '../rules/types'
  import { notation, sequence } from '../numbers/notation'
  import PracticeMove from '../numbers/PracticeMove.svelte'
  import { cardsOnly } from './mode'
  import { actionKey } from '../rules/expression'
  import { renderBase } from './draft'
  import SuggestedMove from './SuggestedMove.svelte'

  export let position: Review
  export let actual: Action
  export let settings: Settings
  export let busy: boolean
  export let pause: () => void
  export let inspect: (value: string) => void
  export let tryLine: (first?: Action, line?: Action[]) => void

  const classic = cardsOnly(settings)
  const played = actionKey(actual)
  let selected = 0
  $: candidate = position.candidates[selected]

  function label({ action, text }: Candidate) {
    if (classic || action.type !== 'play' || !action.cards?.length) return text
    return action.factors?.length ? notation(action) : sequence(action.cards)
  }
</script>

{#if candidate}
  <div class="choices row" role="group" aria-label="候補手を選択">
    {#each position.candidates as move, i}
      {@const cards = label(move)}
      {@const value = classic ? '' : renderBase(move.value, settings.base)}
      <button
        aria-pressed={i === selected}
        on:click={() => {
          pause()
          selected = i
        }}
      >
        <span class="num scroll">
          {cards}
          {#if value && value !== cards && !move.action.factors?.length}<small>
              （{value}）
            </small>{/if}
        </span>
        {#if actionKey(move.action) === played}<small>本譜</small>{/if}
      </button>
    {/each}
  </div>
  <section aria-label="選んだ候補" class="preview">
    <SuggestedMove {candidate} {classic} base={settings.base} {inspect} {tryLine} {busy}>
      <div class="practice" on:toggle|capture={pause}>
        <PracticeMove
          move={candidate}
          {settings}
          reverse={position.view.revolution}
          title="この候補で練習"
          newTab
        />
      </div>
    </SuggestedMove>
  </section>
{:else}
  <p class="muted">探索範囲内に候補がありません。</p>
{/if}

<style>
  .choices {
    gap: 8px 4px;
  }
  .choices button {
    padding-inline: 8px;
    gap: 4px;
    min-width: 44px;
    font-size: var(--md);
  }
  .choices button[aria-pressed='true'] {
    border-color: var(--accent);
    color: var(--accent);
    background: var(--subtle);
    text-decoration: underline 2px;
    text-underline-offset: 4px;
  }
  .choices small {
    flex: none;
    font-weight: 400;
  }
  .preview {
    background: var(--surface);
    padding: 8px 16px 16px;
    border-radius: var(--large-radius);
  }
  .practice:empty {
    display: none;
  }
</style>
