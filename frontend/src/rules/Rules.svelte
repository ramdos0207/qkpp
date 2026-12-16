<script lang="ts">
  import {
    numbers,
    preset,
    presets,
    switches,
    validateDraft,
    type Settings,
    type Preset,
  } from './types'
  import Deck from './Deck.svelte'
  export let config: Settings = preset()
  let details = false
  function select(id: Preset) {
    config = preset(id)
    if (id === 'extended') details = true
  }
  $: classic = config.preset === 'classic'
  $: warning = validateDraft(config)
</script>

<div class="stack">
  <label class="field">
    公式プリセット
    <select value={config.preset} on:change={(e) => select(e.currentTarget.value as Preset)}>
      {#each Object.entries(presets) as [id, name]}<option value={id}>{name}</option>{/each}
    </select>
  </label>
  <details bind:open={details}>
    <summary>ルールの詳細</summary>
    <div class="stack options">
      <div class="grid">
        {#each numbers as n}
          {#if !classic || n.key === 'decks' || n.key === 'jokers'}
            <label class="field">
              {n.label}<input
                aria-label={n.label}
                type="number"
                min={n.min}
                max={n.max}
                bind:value={config[n.key]}
              />
              {#if 'note' in n}<small class="muted">{n.note}</small>{/if}
            </label>
          {/if}
        {/each}
      </div>
      <label class="field">1組の札のリスト<input bind:value={config.deck} /></label>
      <Deck bind:config />
      {#if !classic}
        <label class="field">
          山札の補充<select bind:value={config.refill}>
            <option value="fifo">古い順</option><option value="shuffle">シャッフル</option><option
              value="none"
            >
              補充なし
            </option>
          </select>
        </label>
        <fieldset class="row">
          <legend>出せる数</legend>
          {#each [['prime', '素数'], ['semiprime', '半素数'], ['composite', '合成数']] as pair}
            <label class="check">
              <input type="checkbox" bind:group={config.allow} value={pair[0]} />{pair[1]}
            </label>
          {/each}
        </fieldset>
      {/if}
      {#each switches as [key, label]}
        {#if !classic || key === 'openHands'}<label class="check">
            <input type="checkbox" bind:checked={config[key]} />{label}
          </label>{/if}
      {/each}
      <button on:click={() => select(config.preset)}>公式の設定に戻す</button>
    </div>
  </details>
  {#if warning}<p class="error">{warning}</p>{/if}
</div>

<style>
  .options {
    padding-top: 12px;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(144px, 100%), 1fr));
    gap: 12px;
  }
  input[type='number'] {
    width: 100%;
  }
</style>
