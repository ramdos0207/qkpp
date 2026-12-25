<script lang="ts">
  import { onMount, untrack, type Snippet } from 'svelte'
  import { X } from '@lucide/svelte'
  import type { EventPreset } from './api'
  import { modified, presetLabel, presets, type Settings } from '../rules/types'
  import { differences, reference } from './guide'
  import { openHandsNotice } from './setup'
  import RuleFacts from './RuleFacts.svelte'
  import RuleSheet from './RuleSheet.svelte'

  interface Props {
    settings: Settings
    event?: EventPreset
    close: () => void
    title?: string
    timed?: boolean
    context?: Snippet
    children?: Snippet
  }

  let { settings, event, close, title = '', timed = false, context, children }: Props = $props()

  let modal = $state<HTMLDialogElement>()!
  let against = $state(untrack(() => reference(settings)))
  const changes = $derived(differences(settings, against))
  onMount(() => modal.showModal())
</script>

<dialog
  closedby="any"
  class:wide={!event}
  bind:this={modal}
  aria-label="ルールを確認"
  onclose={close}
>
  <div class="stack">
    <div class="spread heading">
      <h2>ルールを確認</h2>
      <button class="icon" aria-label="閉じる" onclick={() => modal.close()}>
        <X size={20} />
      </button>
    </div>
    <div class="panel overview">
      <div class="stack identity">
        <div class="row">
          <h3>{event?.name ?? presetLabel(settings)}</h3>
          <span class="tag">
            {event ? '自作プリセット' : modified(settings) ? '改変あり' : '公式'}
          </span>
        </div>
        {#if title}<p>{title}</p>{/if}
        {@render context?.()}
        {#if timed}<small class="warning">確認中も時計は進みます。</small>{/if}
        {#if !event && settings.openHands}<p class="warning">{openHandsNotice(settings)}</p>{/if}
      </div>
      {#if !event}
        <section class="stack compare">
          <div class="spread">
            <h3>公式との違い</h3>
            <select bind:value={against} aria-label="比較する公式プリセット">
              {#each Object.entries(presets) as [id, label]}<option value={id}>
                  {label}
                </option>{/each}
            </select>
          </div>
          {#if changes.length}
            <ul>
              {#each changes as line}<li class="number">{line}</li>{/each}
            </ul>
          {:else}
            <p>基本ルールと設定値に違いはありません。</p>
          {/if}
        </section>
      {/if}
    </div>
    {#if event}
      <section class="stack">
        <h3>手番の操作</h3>
        <ul>
          {#each event.actions as action}
            <li>{typeof action.label === 'string' ? action.label : action.id}</li>
          {/each}
        </ul>
      </section>
    {:else}
      <RuleFacts {settings} />
    {/if}
    {@render children?.()}
    {#if !event}<RuleSheet {settings} {against} />{/if}
  </div>
</dialog>

<style>
  dialog {
    width: 560px;
    font-size: var(--sm);
  }
  dialog.wide {
    width: 960px;
    max-width: calc(100% - 32px);
  }
  .overview {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(19rem, 100%), 1fr));
    gap: 16px 24px;
    padding: 16px;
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
  .identity {
    gap: 4px;
  }
  .compare {
    gap: 8px;
  }
  h3 {
    font-size: var(--md);
  }
  select {
    width: auto;
  }
  ul {
    padding-inline-start: 24px;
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
