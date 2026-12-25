<script lang="ts">
  import type { Action, Candidate, Review, Settings } from '../rules/types'
  import { notation, sequence } from '../numbers/notation'
  import { cardsOnly } from './mode'
  import { actionKey } from '../rules/expression'
  import { renderBase } from './draft'
  import SuggestedMove from './SuggestedMove.svelte'

  interface Props {
    position: Review
    actual: Action
    settings: Settings
    busy: boolean
    pause: () => void
    inspect: (value: string) => void
    tryLine: (first?: Action, line?: Action[]) => void
  }

  let { position, actual, settings, busy, pause, inspect, tryLine }: Props = $props()

  const classic = $derived(cardsOnly(settings))
  const played = $derived(actionKey(actual))
  let selected = $state(0)
  const candidate = $derived(position.candidates[selected])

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
        onclick={() => {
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
    <SuggestedMove {candidate} {classic} base={settings.base} {inspect} {tryLine} {busy} />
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
</style>
