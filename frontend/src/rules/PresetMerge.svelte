<script lang="ts">
  import { tick } from 'svelte'
  import { me, toast } from '../app'
  import { proposalChanges } from '../play/setup'
  import { description } from './composition'
  import { drafts } from './drafts'
  import { details, ingredients, merge } from './merge'
  import { findSource, type Sources } from './sources'
  import { starters } from './starters'
  import { moduleKey, presets, preset, type Preset, type Settings, type Shared } from './types'
  import RuleDiff from './RuleDiff.svelte'

  export let config: Settings
  export let shared: Shared[]
  export let importSources: ((s: Sources) => void) | undefined = undefined
  type Source = { title: string; settings: Settings; sources?: Sources }
  const base: Source[] = (Object.keys(presets) as Preset[]).map((key) => ({
    title: presets[key],
    settings: preset(key),
  }))
  let open = false
  let panel: HTMLDetailsElement
  let key = 'base/0'
  let chosen: string[] = ['values']
  let compare = false
  let includeSettings = false
  $: saved = open
    ? drafts($me.id).flatMap((d) =>
        d.project.kind === 'preset'
          ? [{ title: d.name, settings: d.project.settings, sources: d.project.sources }]
          : [],
      )
    : []
  $: sources = [
    { label: '公式プリセット', id: 'base', list: base },
    {
      label: '組み合わせ例',
      id: 'example',
      list: starters.map((s) => ({ title: s.name, settings: s.settings })),
    },
    { label: '端末の下書き', id: 'draft', list: saved },
    {
      label: '共有プリセット',
      id: 'public',
      list: shared.map((s) => ({ title: s.name + ' / ' + s.author, settings: s.settings })),
    },
  ]
  let selected: Source
  $: selected =
    sources.find((g) => g.id === key.split('/')[0])?.list[Number(key.split('/')[1])] ?? base[0]
  $: parts = ingredients(selected.settings)
  $: groups = [...new Set(parts.map((p) => p.group))]
  $: mix = open ? merge(config, selected.settings, chosen) : null
  $: changes = mix ? proposalChanges(config, mix.next) : []
  $: same = mix && JSON.stringify(mix.next) === JSON.stringify(config)
  $: active = chosen.some((k) => k !== 'values')
  function select(ids: string[], on: boolean) {
    chosen = on ? [...new Set([...chosen, ...ids])] : chosen.filter((k) => !ids.includes(k))
  }
  function reset(value: string) {
    key = value
    chosen = ['values']
    compare = false
    includeSettings = false
  }
  async function apply() {
    if (!mix || same || !active || mix.error) return
    const available: Sources = {}
    for (const m of mix.custom) {
      const source = findSource(m, selected.sources ?? {}, shared)
      if (source) available[moduleKey(m)] = structuredClone(source)
    }
    importSources?.(available)
    const note =
      '「' +
      selected.title +
      '」から' +
      (mix.parts.length ? mix.parts.length + '件のルール' : '設定') +
      'を取り込みました。'
    config = mix.next
    reset('base/0')
    open = false
    await tick()
    panel.scrollIntoView({ block: 'nearest' })
    toast(note)
  }
</script>

<details bind:open bind:this={panel}>
  <summary>別のプリセットから一部を取り込む</summary>
  {#if open && mix}
    <div class="stack box">
      <label class="field">
        取り込む元
        <select value={key} on:change={(e) => reset(e.currentTarget.value)}>
          {#each sources as group}
            {#if group.list.length}
              <optgroup label={group.label}>
                {#each group.list as item, i}<option value={group.id + '/' + i}>
                    {item.title}
                  </option>{/each}
              </optgroup>
            {/if}
          {/each}
        </select>
      </label>
      <small>{description(selected.settings)}</small>
      <div class="row">
        <button
          type="button"
          class="link"
          on:click={() =>
            select(
              parts.map((p) => p.key),
              true,
            )}
        >
          ルールをすべて選ぶ
        </button>
        <button type="button" class="link" on:click={() => (chosen = ['values'])}>選び直す</button>
      </div>
      {#each groups as group}
        {@const entries = parts.filter((p) => p.group === group)}
        {@const all = entries.every((p) => chosen.includes(p.key))}
        <div class="stack set">
          <div class="row">
            <b>{group}</b>
            {#if entries.length > 1}
              <button
                class="link"
                type="button"
                on:click={() =>
                  select(
                    entries.map((p) => p.key),
                    !all,
                  )}
              >
                {all ? 'まとめて外す' : 'まとめて選ぶ'}
              </button>
            {/if}
          </div>
          <div class="choices">
            {#each entries as part}
              <label class="check">
                <input
                  type="checkbox"
                  checked={chosen.includes(part.key)}
                  on:change={(e) => select([part.key], e.currentTarget.checked)}
                />
                {part.name}
              </label>
            {/each}
          </div>
        </div>
      {/each}
      <label class="check">
        <input
          type="checkbox"
          checked={chosen.includes('values')}
          on:change={(e) => select(['values'], e.currentTarget.checked)}
        />選んだルールに対応する値も取り込む
      </label>
      <small>出せる数の種類、誤宣言の枚数、山札の補充方法、自作ルールの設定が対象です。</small>
      <details bind:open={includeSettings}>
        <summary>デッキ・枚数・進数・公開設定も選ぶ</summary>
        <div class="choices">
          {#each details as [k, name]}
            {#if k !== 'values'}
              <label class="check">
                <input
                  type="checkbox"
                  checked={chosen.includes(k)}
                  on:change={(e) => select([k], e.currentTarget.checked)}
                />
                {name}
              </label>
            {/if}
          {/each}
        </div>
      </details>
      {#if active}
        <div class="panel stack" aria-live="polite">
          <h4>取り込んだ後の変更点</h4>
          {#if mix.error}<p role="alert" class="error">{mix.error}</p>
          {:else if same}<p>選んだ内容は今の構成と同じです。</p>
          {:else}
            {#if mix.removed.length || mix.dropped.length}<b>
                今の構成から外れるルールがあります。
              </b>{/if}
            {#each changes as line}<small>{line}</small>{/each}
            {#if mix.shared.length}<small>
                ほかのルールでも使う設定　{mix.shared.join('・')}
              </small>{/if}
            {#if !config.openHands && mix.next.openHands}<b class="warning">
                全員の手札が公開されます。
              </b>{/if}
            <details bind:open={compare}>
              <summary>取り込む前後で判定を比べる</summary>
              {#if compare}<RuleDiff
                  before={config}
                  after={mix.next}
                  oldLabel="現在"
                  newLabel="取り込み後"
                />{/if}
            </details>
            <div><button type="button" on:click={apply}>選んだ内容を取り込む</button></div>
          {/if}
        </div>
      {/if}
    </div>
  {/if}
</details>

<style>
  .box {
    gap: 12px;
    padding-top: 12px;
  }
  .choices {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 224px), 1fr));
    gap: 4px 12px;
  }
  .set {
    gap: 4px;
  }
  .choices,
  .check,
  .set {
    font-size: var(--sm);
  }
  .panel.stack {
    gap: 8px;
  }
  select {
    width: 100%;
  }
</style>
