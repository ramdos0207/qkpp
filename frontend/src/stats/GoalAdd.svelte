<script lang="ts">
  import { features } from '../features'
  import { me, toast } from '../app'
  import { digits } from '../numbers/notation'
  import { goals, latest, saveGoal, drill } from './goals'
  export let tokens: string[]
  export let name: string
  export let choices = false
  export let close: () => void = () => {}
  let open = false
  let id = latest($me.id)
  let title = ''
  let index = 0
  let mix = true
  let error = ''
  $: found = $goals.find((g) => g.id === id)
  $: selected = choices ? [tokens[index] ?? tokens[0]] : tokens
  $: add = selected.filter((t) => !found?.items.includes(t))
  function save() {
    try {
      const r = saveGoal(found?.id ?? '', title, selected)
      id = r.id
      title = ''
      open = false
      error = ''
      toast('「' + r.name + '」に' + r.added + '件追加しました。')
    } catch (e) {
      error = (e as Error).message
    }
  }
</script>

{#if features.stats && tokens.length}
  <details bind:open>
    <summary>
      {choices || !features.learn ? '覚えたい数に追加' : 'この範囲で練習・リストに追加'}{choices
        ? ''
        : '　' + tokens.length + '件'}
    </summary>
    {#if open}
      <div class="stack body">
        {#if choices}
          {#if tokens.length > 1}
            <label class="field">
              覚えたい札の並び
              <select bind:value={index}>
                {#each tokens as token, i}<option value={i}>{token}　{digits(token)}</option>{/each}
              </select>
            </label>
          {:else}<b class="num">
              {tokens[0]}{digits(tokens[0]) === tokens[0] ? '' : '　' + digits(tokens[0])}
            </b>{/if}
        {:else if features.learn}
          <div class="row">
            <button on:click={() => drill(name, tokens, mix)}>暗記練習を始める</button>
            <label class="check">
              <input type="checkbox" bind:checked={mix} />1か所変えた数を混ぜる
            </label>
          </div>
        {/if}
        <div class="row end">
          {#if $goals.length}
            <label class="field">
              保存先
              <select
                value={found?.id ?? ''}
                on:change={(e) => {
                  id = e.currentTarget.value
                  error = ''
                }}
              >
                <option value="">新しいリスト</option>
                {#each $goals as list}<option value={list.id}>
                    {list.name}（{list.items.length}件）
                  </option>{/each}
              </select>
            </label>
          {/if}
          {#if !found}
            <label class="field">
              新しいリスト名
              <input bind:value={title} maxlength="32" placeholder="例　3枚の切り札" />
            </label>
          {/if}
          <button on:click={save} disabled={!add.length || (!title.trim() && !found)}>
            {add.length ? add.length + '件を追加' : '登録済み'}
          </button>
        </div>
        <small>
          この端末にリストごとに200件まで保存します。 <a href="#/stats/goals" on:click={close}>
            覚えたい数を見る
          </a>
        </small>
        {#if error}<small role="alert" class="error">{error}</small>{/if}
      </div>
    {/if}
  </details>
{/if}

<style>
  .body {
    padding: 12px 0;
    gap: 12px;
  }
  .end {
    align-items: end;
  }
  label {
    font-size: var(--sm);
    max-width: 100%;
  }
  select,
  input {
    max-width: 100%;
  }
</style>
