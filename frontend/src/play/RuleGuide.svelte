<script lang="ts">
  import { onMount } from 'svelte'
  import { X } from 'lucide-svelte'
  import { presetLabel, presets, type Settings } from '../rules/types'
  import { differences, overview, reference } from './guide'
  import { moduleName, openHandsNotice, parameter, ruleDescription } from './setup'
  import RuleDetails from './RuleDetails.svelte'

  export let settings: Settings
  export let close: () => void
  export let title = ''
  export let timed = false

  let modal: HTMLDialogElement
  let against = reference(settings)
  $: changes = differences(settings, against)
  $: summary = overview(settings)
  onMount(() => modal.showModal())
</script>

<dialog bind:this={modal} aria-label="ルールを確認" on:close={close}>
  <div class="stack">
    <div class="spread heading">
      <h2>ルールを確認</h2>
      <button class="icon" aria-label="閉じる" on:click={() => modal.close()}>
        <X size={20} />
      </button>
    </div>
    <div>
      {#if title}<strong>{title}</strong>{/if}
      <p>{presetLabel(settings)}</p>
      <slot name="context" />
      {#if timed}<small class="warning">確認中も時計は進みます。</small>{/if}
      {#if settings.openHands}<p class="warning">{openHandsNotice(settings)}</p>{/if}
    </div>
    <dl class="panel">
      {#each summary as [key, value]}
        <dt>{key}</dt>
        <dd>{value}</dd>
      {/each}
    </dl>
    <section class="stack compare">
      <div class="spread">
        <h3>公式との違い</h3>
        <select bind:value={against} aria-label="比較する公式プリセット">
          {#each Object.entries(presets) as [id, label]}<option value={id}>{label}</option>{/each}
        </select>
      </div>
      {#if changes.length}
        <ul>
          {#each changes as line}<li class="number">{line}</li>{/each}
        </ul>
      {:else}
        <p>基本ルールと設定値に違いはありません。</p>
      {/if}
      {#if settings.systemRules}
        <small class="muted">組み合わせて作ったルールはレート戦の対象外です。</small>
      {/if}
    </section>
    {#if settings.modules.length}
      <section class="stack additions">
        <h3>追加・差し替えの内容</h3>
        {#each settings.modules as mod}
          <div>
            <b>{moduleName(mod)}</b>
            {#if ruleDescription(mod)}<p>{ruleDescription(mod)}</p>{/if}
            {#each mod.params as param}
              <p>{param.description}　<b class="number">{parameter(settings, param)}</b></p>
            {/each}
          </div>
        {/each}
      </section>
    {/if}
    <RuleDetails {settings} {against} showChanges={false} />
    <slot />
  </div>
</dialog>

<style>
  dialog {
    width: 560px;
    font-size: var(--sm);
  }
  .heading {
    position: sticky;
    top: -24px;
    background: var(--bg);
    margin-top: -12px;
    padding-block: 12px;
    margin-bottom: -12px;
    z-index: 1;
  }
  .compare,
  .additions {
    gap: 8px;
  }
  h3 {
    font-size: var(--md);
  }
  dl {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: 4px 16px;
    padding: 16px;
  }
  dt {
    color: var(--muted);
  }
  dd {
    font-weight: 700;
  }
  select {
    width: auto;
  }
  ul {
    padding-inline-start: 20px;
  }
  li + li {
    margin-top: 4px;
  }
  @media (max-width: 767px) {
    .heading {
      top: -16px;
    }
  }
</style>
