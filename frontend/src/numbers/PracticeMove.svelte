<script lang="ts">
  import { features } from '../features'
  import { prefs } from '../app'
  import { cardsOnly } from '../play/mode'
  import type { Settings } from '../rules/types'
  import { arrangeLink } from './arrange'
  import { familyLink, spelling } from './families'
  import { practiceParts, type Declaration } from './practice-parts'
  import PracticeAdd from './PracticeAdd.svelte'
  export let move: Declaration | undefined
  export let settings: Settings | undefined = undefined
  export let reverse = false
  export let title = 'この手で練習'
  export let newTab = false
  export let add = true
  let index = 0
  $: enabled = features.learn && (!settings || (settings.base === 10 && !cardsOnly(settings)))
  $: choices = enabled ? practiceParts(move).filter((p) => add || p.arrange || p.shape) : []
  $: item = choices[index] ?? choices[0]
  $: numeric = $prefs.notation === 'numbers'
  $: tab = newTab ? '_blank' : undefined
  $: identity = choices.map((part) => part.cards + '=' + part.number).join('/')
  $: if (identity) index = 0
</script>

{#if item}
  {#key identity}
    <details>
      <summary>{title}</summary>
      <div class="stack body">
        {#if choices.length > 1}
          <label class="field">
            練習する数
            <select bind:value={index}>
              {#each choices as choice, i}
                <option value={i}>{choice.label}　{choice.number}</option>
              {/each}
            </select>
          </label>
        {/if}
        <div class="row number">
          <strong>{item.number}</strong>
          {#if spelling(item.cards, numeric) !== item.number}<span>
              {spelling(item.cards, numeric)}
            </span>{/if}
          {#if item.values.length}<small>X = {item.values.join('、')}</small>{/if}
        </div>
        {#if add && item.token}
          <div>
            {#key item.token}<PracticeAdd input={item.token} {newTab} memo />{/key}
          </div>
        {/if}
        {#if item.arrange}
          <a
            href={arrangeLink(item.arrange) + (reverse ? '/reverse' : '')}
            target={tab}
            rel="noopener"
          >
            同じ{item.cards.length}枚で{reverse ? '最小' : '最大'}の素数を探す
          </a>
        {/if}
        {#if item.shape}
          <a href={familyLink(item.shape)} target={tab} rel="noopener">
            {spelling(item.shape, numeric)}で1枚ずつ変える
          </a>
        {/if}
        {#if newTab && (item.arrange || item.shape)}<small>練習は別のタブで開きます。</small>{/if}
      </div>
    </details>
  {/key}
{/if}

<style>
  .body {
    gap: 8px;
    padding: 8px 0;
  }
</style>
