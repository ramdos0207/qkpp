<script lang="ts">
  import { online, prefs } from '../app'
  import { notation } from '../numbers/notation'
  import type { Action, Candidate } from '../rules/types'
  import Played from './Played.svelte'

  interface Props {
    candidate: Candidate
    classic: boolean
    base: number
    inspect: (value: string) => void
    tryLine: (first?: Action, line?: Action[]) => void
    busy: boolean
    tryLabel?: string
  }

  let {
    candidate,
    classic,
    base,
    inspect,
    tryLine,
    busy,
    tryLabel = 'この手を試す',
  }: Props = $props()
</script>

<div class="stack suggestion">
  <div class="row">
    <Played action={candidate.action} {classic} {base} size={(36 * $prefs.cardSize) / 100} />
  </div>
  {#if classic || base !== 10 || candidate.text !== candidate.value}
    <small class="muted num scroll">数譜　{candidate.text}</small>
  {/if}
  <p>{candidate.reason}</p>
  {#if candidate.line && candidate.line.length > 1}
    {@const line = candidate.line}
    <div class="line">
      <b>
        {line.some((a) => a.type === 'pass') ? '相手がパスした場合の上がり方' : '上がりまでの手順'}
      </b>
      <div class="row sequence">
        {#each line as step, i}
          <span class="num scroll">{i ? '→ ' : ''}{notation(step)}</span>
        {/each}
      </div>
    </div>
  {/if}
  <div class="row">
    <button disabled={busy || !$online} onclick={() => tryLine(candidate.action)}>
      {tryLabel}
    </button>
    {#if candidate.line && candidate.line.length > 1}
      <button disabled={busy || !$online} onclick={() => tryLine(undefined, candidate.line)}>
        手順を卓で見る
      </button>
    {/if}
    {#if !classic && candidate.value && candidate.value !== 'X'}
      <button class="link" onclick={() => inspect(candidate.value)}>数の性質を見る</button>
    {/if}
  </div>
</div>

<style>
  .suggestion {
    gap: 8px;
    font-size: var(--sm);
  }
  .row:first-child {
    gap: 4px 16px;
    font-size: var(--lg);
  }
  .line {
    border-left: 4px solid var(--line);
    padding-left: 12px;
  }
  .sequence {
    gap: 0 4px;
  }
  button.link {
    min-height: 32px;
  }
</style>
