<script lang="ts">
  import { onDestroy } from 'svelte'
  import { isCut, type Play, type SetOfPlays } from '../plans/cover'
  import type { FinishRequest, Finishes } from '../plans/finish'
  import { formula } from './notation'

  interface Props {
    current: string
    count: number
    hand: SetOfPlays
    first: number[]
    soloX: boolean
    reverse: boolean
  }

  let { current, count, hand, first, soloX, reverse }: Props = $props()

  let worker: Worker | undefined
  let result = $state<Finishes>()
  let error = $state(false)
  function run(request: FinishRequest) {
    worker?.terminate()
    worker = undefined
    result = undefined
    error = false
    if (!request.first.length && !request.soloX) {
      result = { options: [], partial: false }
      return
    }
    const job = new Worker(new URL('../plans/finish.worker.ts', import.meta.url), {
      type: 'module',
    })
    worker = job
    job.onmessage = ({ data }) => {
      if (job === worker) result = data
      job.terminate()
    }
    job.onerror = () => {
      if (job === worker) error = true
      job.terminate()
    }
    job.postMessage($state.snapshot(request))
  }
  $effect(() => {
    run({ cards: current.replaceAll('1', 'A'), hand, first, soloX, reverse })
  })
  onDestroy(() => worker?.terminate())
</script>

{#snippet declaration(move: Play)}
  <strong class="number">{formula(move.text)}</strong>
  {#if move.values.length}<small>X = {move.values.join('、')}</small>{/if}
  {#if move.probable}<small>確率的判定</small>{/if}
{/snippet}

<section class="stack" aria-label="組み切りの候補">
  {#if error}
    <p role="alert">組み切りを計算できませんでした。もう一度探してください。</p>
  {:else if result}
    {#if result.immediate}
      <div class="row finish">
        <span>1手で上がり</span>
        {@render declaration(result.immediate)}
      </div>
    {/if}
    {#each result.options as option, index}
      <div class="stack line" class:best={index === 0}>
        <div class="spread">
          <strong>{option.plays.length}手で組み切り</strong>
          <small>
            {option.passes ? '全員のパスが' + option.passes + '回必要' : '続けて上がれます'}
          </small>
        </div>
        <div class="row route">
          {#each option.plays as move, i}
            <div class="step">
              {#if i}<span aria-hidden="true">→</span>{/if}
              <div>
                {@render declaration(move)}
                <small>
                  {i === option.plays.length - 1
                    ? '上がり'
                    : isCut(move)
                      ? '場流し'
                      : move.special
                        ? '革命・パス待ち'
                        : 'パス待ち'}
                </small>
              </div>
            </div>
          {/each}
        </div>
      </div>
    {/each}
    {#if !result.immediate && !result.options.length}
      <p>手札を使い切る組み方が見つかりませんでした。上限枚数や初手の条件を変えてください。</p>
    {:else if result.options.length}
      <small class="muted">場流しと、同じ枚数の中で強い数を優先します。</small>
    {/if}
    {#if hand.partial || result.partial}
      <small class="warning">
        探索の上限に達したため、一部の候補だけを調べました。{#if count > 11}12枚以上の出し方は素数だけを調べます。{/if}
      </small>
    {/if}
  {:else}
    <p>組み切りを探しています…</p>
  {/if}
</section>

<style>
  section {
    gap: 8px;
  }
  .line {
    gap: 8px;
    padding: 8px 12px;
    background: var(--surface);
    border-radius: var(--radius);
    font-size: var(--sm);
  }
  .best,
  .finish {
    background: var(--subtle);
    padding: 12px;
    border-radius: var(--radius);
  }
  .finish > span,
  .best .spread strong {
    color: var(--accent);
    font-weight: 700;
  }
  .route {
    align-items: start;
    gap: 8px;
  }
  .step {
    display: flex;
    align-items: baseline;
    gap: 8px;
    min-width: 0;
    max-width: 100%;
  }
  .step > div {
    text-align: center;
    min-width: 0;
  }
  .step small {
    display: block;
    color: var(--muted);
  }
  .number {
    font-variant-numeric: tabular-nums;
    letter-spacing: 0;
    overflow-wrap: anywhere;
    min-width: 0;
    font-size: var(--md);
  }
  .best .number,
  .finish .number {
    font-size: var(--lg);
  }
</style>
