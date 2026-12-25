<script lang="ts">
  import {
    modified,
    numbers,
    openHandsLabel,
    preset,
    presets,
    switches,
    validateDraft,
    type Settings,
    type Preset,
  } from './types'
  import { descriptions } from './descriptions'
  import Penalty from './Penalty.svelte'
  import Deck from './Deck.svelte'
  import NumberKinds from './NumberKinds.svelte'

  interface Props {
    config?: Settings
  }

  let { config = $bindable(preset()) }: Props = $props()
  function select(id: Preset) {
    config = preset(id)
  }
  const classic = $derived(config.preset === 'classic')
  const warning = $derived(validateDraft(config))
  const changed = $derived(modified(config))
</script>

{#snippet numberInput(key: (typeof numbers)[number]['key'])}
  {@const n = numbers.find((item) => item.key === key)!}
  <label class="field">
    {n.label}
    <input aria-label={n.label} type="number" min={n.min} max={n.max} bind:value={config[key]} />
    {#if 'note' in n}<small class="muted">{n.note}</small>{/if}
  </label>
{/snippet}

<div class="columns">
  <div class="stack main">
    <div class="stack selection">
      <h3>公式プリセット</h3>
      <select
        aria-label="公式プリセット"
        value={config.preset}
        onchange={(e) => select(e.currentTarget.value as Preset)}
      >
        {#each Object.entries(presets) as [id, name]}<option value={id}>{name}</option>{/each}
      </select>
      {#if changed}
        <div class="spread">
          <small class="accent">公式の設定から変更あり</small>
          <button onclick={() => select(config.preset)}>公式の設定に戻す</button>
        </div>
      {:else}
        <small class="muted">{descriptions[config.preset]}</small>
      {/if}
    </div>

    <section class="stack">
      <h3>配札と進行</h3>
      {#if classic}
        <small class="muted">すべての札を配り、ダイヤの3を持つ人から始めます。</small>
      {:else}
        <div class="grid">
          {@render numberInput('handSize')}
          <label class="field">
            山札の補充<select bind:value={config.refill}>
              <option value="fifo">古い順</option><option value="shuffle">シャッフル</option>
              <option value="none">補充しない</option>
            </select>
          </label>
          <div class="penalty">
            <Penalty value={config.penalty} max={54} change={(n) => (config.penalty = n)} />
          </div>
        </div>
      {/if}
      <label class="check">
        <input type="checkbox" bind:checked={config.openHands} />
        {openHandsLabel}
      </label>
    </section>
    {#if !classic}
      <section class="stack">
        <h3>数の判定</h3>
        <div class="grid">
          {@render numberInput('base')}
          <div class="kinds">
            <NumberKinds selected={config.allow} change={(values) => (config.allow = values)} />
          </div>
        </div>
        <div class="row">
          {#each switches as [key, label]}
            <label class="check">
              <input type="checkbox" bind:checked={config[key]} />{label}
            </label>
          {/each}
        </div>
      </section>
    {/if}
  </div>
  <section class="stack deck">
    <h3>デッキ</h3>
    <div class="grid">
      {@render numberInput('decks')}
      {@render numberInput('jokers')}
    </div>
    <label class="field">
      1組の札のリスト<input class="number" bind:value={config.deck} />
    </label>
    <Deck bind:config />
  </section>
</div>
{#if warning}<p role="alert" class="error">{warning}</p>{/if}

<style>
  .selection {
    gap: 8px;
  }
  .columns {
    display: flex;
    flex-wrap: wrap;
    align-items: start;
    gap: 24px;
  }
  .main {
    flex: 1 1 18rem;
  }
  .deck {
    flex: 1 1 21rem;
  }
  section {
    gap: 12px;
  }
  .main section {
    padding-top: 16px;
    border-top: 2px solid var(--line);
  }
  .grid {
    display: flex;
    flex-wrap: wrap;
    align-items: start;
    gap: 12px 16px;
  }
  .grid .field {
    flex: 1 1 9rem;
  }
  .penalty,
  .kinds {
    flex: 1 1 100%;
  }
  .field small {
    font-weight: 400;
  }
  .row {
    gap: 4px 16px;
  }
</style>
