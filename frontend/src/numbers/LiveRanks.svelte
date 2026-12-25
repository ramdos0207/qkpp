<script lang="ts">
  import { prefs } from '../app'
  import { ranks, label } from './notation'
  interface Props {
    draw: string
    penalties: string
    many?: boolean
    disabled?: boolean
  }

  let {
    draw = $bindable(),
    penalties = $bindable(),
    many = false,
    disabled = false,
  }: Props = $props()
  let target = $state<'draw' | 'penalty'>()
  $effect(() => {
    if (!many && target === 'penalty') target = undefined
  })
  function choose(rank: string) {
    if (target === 'draw') {
      draw = rank
      target = undefined
    } else if (penalties.length < 128) penalties += rank
  }
</script>

<div class="stack choice">
  <div class="row">
    <button
      type="button"
      class="link"
      {disabled}
      aria-expanded={target === 'draw'}
      onclick={() => (target = target === 'draw' ? undefined : 'draw')}
    >
      引いた札を選ぶ
    </button>
    {#if many}
      <button
        type="button"
        class="link"
        {disabled}
        aria-expanded={target === 'penalty'}
        onclick={() => (target = target === 'penalty' ? undefined : 'penalty')}
      >
        ペナルティの札を選ぶ
      </button>
    {/if}
  </div>
  {#if target}
    <div
      class="ranks"
      role="group"
      aria-label={target === 'draw' ? 'ドローの札' : 'ペナルティの札'}
    >
      {#each ranks as c}
        <button type="button" {disabled} onclick={() => choose(c)}>
          {label(c, $prefs.notation === 'numbers')}
        </button>
      {/each}
    </div>
    <div class="row">
      {#if target === 'penalty'}
        <button {disabled} onclick={() => (penalties = penalties.slice(0, -1))}>1枚消す</button>
        <button {disabled} onclick={() => (penalties = '')}>すべて消す</button>
      {:else}
        <button {disabled} onclick={() => choose('')}>ドローなし</button>
      {/if}
      <button type="button" onclick={() => (target = undefined)}>閉じる</button>
    </div>
  {/if}
</div>

<style>
  .ranks {
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    gap: 4px;
  }
  .ranks button {
    min-height: 44px;
    padding: 4px;
    font-size: var(--lg);
    font-weight: 700;
  }
  .choice {
    gap: 8px;
  }
  .choice .row {
    gap: 8px;
  }
  .choice .link[aria-expanded='true'] {
    font-weight: 700;
  }
</style>
