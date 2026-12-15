<script lang="ts">
  import { tick } from 'svelte'
  import { assemble, searchRule, type Entry } from './library'
  import { moduleKey, systemRules, type Module, type Settings } from './types'
  import { proposalChanges, ruleDescription } from '../play/setup'
  import RuleDiff from './RuleDiff.svelte'

  export let config: Settings
  export let items: { m: Module; author: string; local?: Entry }[]
  export let commit: (settings: Settings, chosen: Entry[]) => void

  let open = false
  let preview: HTMLElement
  let search = ''
  let origin = ''
  let selection: string[] = []
  let scope = ''
  let page = 1
  let compare = false
  $: keys = new Map(items.map((item) => [moduleKey(item.m), item]))
  $: chosen = selection.flatMap((k) => (keys.has(k) ? [keys.get(k)!] : []))
  $: proposal = chosen.length
    ? assemble(
        config,
        chosen.map((e) => e.m),
      )
    : undefined
  $: changes = proposal ? proposalChanges(config, proposal.config) : []
  $: matches = items.filter(
    ({ m, author, local }) =>
      (!origin || (local ? 'local' : author ? 'shared' : 'builtin') === origin) &&
      (!scope || (m.replaces ? systemRules[m.replaces].group : '追加') === scope) &&
      searchRule(m, search, author, local?.note ?? ''),
  )
  $: categories = [
    ...new Set(items.map(({ m }) => (m.replaces ? systemRules[m.replaces].group : '追加'))),
  ]
  $: if (matches) page = 1
  function apply() {
    if (!proposal || proposal.error) return
    commit(
      proposal.config,
      chosen.flatMap((e) => (e.local ? [e.local] : [])),
    )
    selection = []
    search = ''
    page = 1
    origin = ''
    scope = ''
    open = false
    compare = false
  }
  export async function propose(m: Module) {
    open = true
    selection = [moduleKey(m)]
    await tick()
    preview?.scrollIntoView({ block: 'nearest' })
  }
</script>

<details bind:open>
  <summary>検索して組み合わせる{chosen.length ? '　' + chosen.length + '件を選択中' : ''}</summary>
  {#if open}
    <div class="stack inside">
      <label class="field">
        名前・作者・設定・メモ
        <input type="search" bind:value={search} placeholder="例　ドロー" />
      </label>
      <div class="row">
        <select aria-label="ルールの保存場所" bind:value={origin}>
          <option value="">すべて</option>
          <option value="local">手元のルール</option>
          <option value="builtin">すぐに使えるルール</option>
          <option value="shared">みんなのルール</option>
        </select>
        <select aria-label="差し替える場所" bind:value={scope}>
          <option value="">すべての処理</option>
          {#each categories as group}<option value={group}>{group}</option>{/each}
        </select>
        <small>{matches.length}件</small>
      </div>
      {#each matches.slice(0, page * 8) as { m, author, local } (moduleKey(m))}
        <label class="choice">
          <input
            type="checkbox"
            checked={selection.includes(moduleKey(m))}
            on:change={(e) =>
              (selection = e.currentTarget.checked
                ? [...selection, moduleKey(m)]
                : selection.filter((k) => k !== moduleKey(m)))}
          />
          <span class="stack">
            <b>{m.name}</b>
            <small>
              {local ? '手元' : author || '組み込み'} ・ {m.replaces
                ? systemRules[m.replaces].name + 'の差し替え'
                : '追加ルール'} ・ <span class="num">{m.hash.slice(0, 8)}</span>
            </small>
            {#if ruleDescription(m)}<small>{ruleDescription(m)}</small>{/if}
            {#if local?.note}<small>{local.note}</small>{/if}
            {#if m.params.length}<small class="muted">
                設定　{m.params.map((p) => p.description).join('・')}
              </small>{/if}
          </span>
        </label>
      {:else}
        <small>一致するルールがありません。検索条件を変えてください。</small>
      {/each}
      {#if matches.length > page * 8}<div>
          <button type="button" on:click={() => page++}>次の8件</button>
        </div>{/if}
      {#if proposal}
        <div class="panel stack" bind:this={preview}>
          <h4>変更の確認</h4>
          <div class="row">
            {#each chosen as { m }}
              <button
                type="button"
                aria-label={m.name + 'を選択から外す'}
                on:click={() => (selection = selection.filter((k) => k !== moduleKey(m)))}
              >
                {m.name} ×
              </button>
            {/each}
          </div>
          {#if proposal.error}
            <p role="alert" class="error">{proposal.error}</p>
          {:else}
            {#if proposal.removed.length || proposal.lost.length}<b>
                今の構成から外れるルールがあります。
              </b>{/if}
            {#each changes as item}<small>{item}</small>{/each}
            <details bind:open={compare}>
              <summary>同じ札で判定を比べる</summary>
              {#if compare}
                <RuleDiff
                  before={config}
                  after={proposal.config}
                  oldLabel="現在"
                  newLabel="変更後"
                />
              {/if}
            </details>
          {/if}
          <div class="row">
            <button type="button" disabled={!!proposal.error} on:click={apply}>
              {chosen.length}件を反映
            </button>
            <button type="button" class="link" on:click={() => (selection = [])}>選択を解除</button>
          </div>
        </div>
      {/if}
    </div>
  {/if}
</details>

<style>
  .inside {
    padding-top: 12px;
    gap: 12px;
  }
  .choice {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    align-items: start;
    gap: 8px;
    cursor: pointer;
  }
  .choice .stack {
    gap: 4px;
  }
  .panel.stack {
    gap: 8px;
  }
  select {
    max-width: 100%;
  }
  .num {
    letter-spacing: 0;
  }
</style>
