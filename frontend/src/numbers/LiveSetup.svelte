<script lang="ts">
  import type { Setup } from './board'
  import { audiences, type LiveOptions } from './live-screen'

  export let setup: Setup
  export let options: LiveOptions
  export let recording: boolean
  export let locked: boolean
  $: full = recording && options.full
  $: canAnalyze = full && !options.later && setup.players.length <= 16
  $: if (!canAnalyze && options.audience === 'analysis') options.audience = 'players'
</script>

<div class="stack">
  <h2>対局前の設定</h2>
  <div class="settings">
    <section class="stack panel">
      <h3>判定と記録</h3>
      <div class="roles" role="group" aria-label="対局支援モード">
        <button disabled={locked} aria-pressed={!recording} on:click={() => (recording = false)}>
          審判
        </button>
        <button disabled={locked} aria-pressed={recording} on:click={() => (recording = true)}>
          審判+記録
        </button>
      </div>
      <label class="field">
        この端末に表示する情報
        <select bind:value={options.detail}>
          <option value={false}>判定結果だけ</option>
          <option value={true}>詳細も表示</option>
        </select>
      </label>
      <label class="check">
        <input type="checkbox" bind:checked={options.auto} />判定するたびに時計を切り替える
      </label>
      {#if recording}
        <label class="check">
          <input type="checkbox" disabled={locked} bind:checked={options.full} />フル数譜モード
        </label>
        {#if full}
          <label class="field">
            初期手札
            <select bind:value={options.later} disabled={locked}>
              <option value={false}>開始前に入力する</option>
              <option value={true}>終局後に数譜から補完</option>
            </select>
          </label>
          {#if !options.later}
            <div class="hands">
              {#each setup.players as player, i}
                <label class="field">
                  第{i + 1}席　{player.name}の初期手札
                  <input
                    class="number"
                    disabled={locked}
                    bind:value={player.hand}
                    maxlength="256"
                    placeholder="例　A237QKX"
                    autocomplete="off"
                    spellcheck="false"
                  />
                </label>
              {/each}
            </div>
          {/if}
        {/if}
      {/if}
    </section>
    <section class="stack">
      <h3>ミラーリング画面</h3>
      <label class="field">
        共有する情報
        <select bind:value={options.audience}>
          <option value="players">{audiences.players}</option>
          <option value="spectators">{audiences.spectators}</option>
          <option value="analysis" disabled={!canAnalyze}>
            {audiences.analysis}（推定勝率・候補手）
          </option>
        </select>
      </label>
      {#if options.audience === 'analysis'}
        <p class="warning">
          共有中は配札と手順をサーバーで分析します。候補手から手札が分かることがあるため、競技者に見せないでください。
        </p>
      {:else if !canAnalyze}
        <small class="muted">分析には「審判+記録」のフル数譜と2〜16席の初期手札が必要です。</small>
      {/if}
    </section>
  </div>
</div>

<style>
  .settings,
  .hands,
  .roles {
    display: grid;
    gap: 16px;
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .settings {
    gap: 24px;
    align-items: start;
  }
  .hands {
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 13rem), 1fr));
  }
  .roles {
    gap: 4px;
  }
  .roles button[aria-pressed='true'] {
    border-color: var(--accent);
    color: var(--accent);
    background: var(--subtle);
  }
  select {
    font-size: var(--sm);
  }
  input.number,
  select {
    min-width: 0;
    width: 100%;
    text-overflow: ellipsis;
  }
  @media (max-width: 767px) {
    .settings,
    .hands {
      grid-template-columns: minmax(0, 1fr);
      gap: 16px;
    }
  }
</style>
