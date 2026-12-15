<script lang="ts">
  import {
    activeRules,
    classicRules,
    isClassic,
    isRaw,
    numberRules,
    preset,
    presets,
    systemRules,
    type Settings,
    type SystemRule,
    type Preset,
  } from './types'
  import { conflicts, emptyGame, groups, ids, recipe, toggle, modeLabel } from './composition'
  import { policies } from './policies'
  import { merge } from './merge'
  import { conditionTargets } from './conditions'
  import { Undo2, Redo2 } from 'lucide-svelte'
  export let config: Settings
  export let expanded = false
  export let customize: ((id: SystemRule, visual?: boolean) => void) | undefined = undefined
  let panel: HTMLDetailsElement
  let last = structuredClone(config)
  let open = expanded
  export function reveal() {
    open = true
    panel?.scrollIntoView({ block: 'start' })
  }
  let group = ''
  let query = ''
  let using = false
  let before: Settings[] = []
  let after: Settings[] = []
  let feedback = ''
  let reference: Preset = config.preset
  $: active = activeRules(config)
  $: selected = new Set(active)
  $: target = activeRules(preset(reference))
  $: missing = target.filter((id) => !selected.has(id))
  $: completion = open && missing.length > 1 ? merge(config, preset(reference), missing) : null
  $: extra = active.filter((id) => !target.includes(id))
  $: visible = ids.filter(
    (id) =>
      (!group || systemRules[id].group === group) &&
      (!using || selected.has(id)) &&
      [systemRules[id].name, systemRules[id].description, systemRules[id].group, id]
        .join(' ')
        .toLowerCase()
        .includes(query.trim().toLowerCase()),
  )
  $: warnings = conflicts(config)
  function remember(stack: Settings[], item = config) {
    return [...stack.slice(-23), structuredClone(item)]
  }
  function recordExternal(next: Settings) {
    if (JSON.stringify(last) === JSON.stringify(next)) return
    if (last.preset !== next.preset) reference = next.preset
    before = remember(before, last)
    last = structuredClone(next)
    after = []
    feedback = ''
  }
  $: recordExternal(config)
  function resetView() {
    query = ''
    group = ''
    using = false
    open = true
  }
  function change(next: Settings, text: string) {
    before = remember(before)
    config = next
    last = structuredClone(next)
    after = []
    feedback = text
  }
  function restore(back: boolean) {
    if (back) {
      after = remember(after)
      config = before[before.length - 1]
      before = before.slice(0, -1)
    } else {
      before = remember(before)
      config = after[after.length - 1]
      after = after.slice(0, -1)
    }
    if (last.preset !== config.preset) reference = config.preset
    last = structuredClone(config)
    feedback = back ? '前の構成に戻しました。' : '構成の変更をやり直しました。'
  }
  function choose(id: SystemRule, on: boolean) {
    const next = toggle(config, id, on)
    const removed = active.filter((r) => r !== id && !next.systemRules!.includes(r))
    const added = next.systemRules!.filter((r) => r !== id && !selected.has(r))
    let note = systemRules[id].name + (on ? 'を追加しました。' : 'を外しました。')
    if (added.length) note += added.map((r) => systemRules[r].name).join('、') + 'も追加しました。'
    if (removed.length)
      note += removed.map((r) => systemRules[r].name).join('、') + 'も外しました。'
    change(next, note)
  }
  function blank() {
    resetView()
    change(emptyGame(), 'すべてのルールを外し、配札とデッキを初期値に戻しました。')
  }
  function loadReference() {
    resetView()
    change(recipe(reference), presets[reference] + 'のルールと設定をコピーしました。')
  }
</script>

<section class="stack compose" aria-label="基本の名前付きルール">
  <div class="spread">
    <h3>
      名前付きルール <span class="num">
        {active.length + config.modules.filter((m) => !m.replaces).length}件
      </span>
    </h3>
    <button type="button" class="link" on:click={blank}>空のゲームから組む</button>
  </div>
  {#if !active.length && !config.modules.length}
    <small class="muted">
      好きな札を好きな枚数だけ出せます。手札をなくすと上がりです。ここにルールを追加できます。
    </small>
  {/if}
  {#if active.length || config.modules.length}
    <details class="included">
      <summary>使うルールを一覧で見る</summary>
      {#each groups as g}
        {@const enabled = ids.filter((id) => selected.has(id) && systemRules[id].group === g)}
        {#if enabled.length}
          <div class="row enabled">
            <b>{g}</b>
            {#each enabled as id}
              {@const replacement = config.modules.find((m) => m.replaces === id)}
              <button
                type="button"
                class="link"
                aria-label={systemRules[id].name + 'を一覧から外す'}
                on:click={() => choose(id, false)}
              >
                {replacement?.name || systemRules[id].name}　×
              </button>
            {/each}
          </div>
        {/if}
      {/each}
      {#if config.modules.some((m) => !m.replaces)}
        <p>
          追加　{config.modules
            .filter((m) => !m.replaces)
            .map((m) => m.name)
            .join(' → ')}
        </p>
      {/if}
    </details>
  {/if}
  <details bind:this={panel} bind:open>
    <summary>{open ? '基本ルールを選ぶ' : '基本ルールを確認・変更'}　{modeLabel(config)}</summary>
    <div class="stack inner">
      <div class="panel stack">
        <div class="spread">
          <label class="field">
            お手本
            <select bind:value={reference}>
              {#each Object.entries(presets) as [id, name]}<option value={id}>{name}</option>{/each}
            </select>
          </label>
          <button type="button" on:click={loadReference}>この構成で組み直す</button>
        </div>
        {#if missing.length}
          <details>
            <summary class="num">
              {target.length - missing.length} / {target.length}件　足りないルールを追加
            </summary>
            <div class="row needed">
              {#each missing as id}<button
                  type="button"
                  class="link"
                  on:click={() => choose(id, true)}
                >
                  {systemRules[id].name}を追加
                </button>{/each}
            </div>
            {#if completion}
              <div class="stack fill">
                <small>
                  今の配札と設定値を残し、不足分だけを追加します。設定値もお手本に合わせるには「この構成で組み直す」を使ってください。
                </small>
                {#if completion.removed.length}
                  <small class="warning">
                    組み合わせられないため外れるルール　{completion.removed
                      .map((id) => systemRules[id].name)
                      .join('、')}
                  </small>
                {/if}
                {#if completion.dropped.length}
                  <small class="warning">
                    外れる差し替え　{completion.dropped.map((m) => m.name).join('、')}
                  </small>
                {/if}
                {#if completion.error}
                  <small class="error">{completion.error}</small>
                {:else}
                  <div>
                    <button
                      type="button"
                      on:click={() =>
                        completion &&
                        change(
                          completion.next,
                          missing.length + '件の基本ルールをまとめて追加しました。',
                        )}
                    >
                      不足の{missing.length}件をまとめて追加
                    </button>
                  </div>
                {/if}
              </div>
            {/if}
          </details>
        {:else}
          <small>{target.length}件の基本ルールがそろっています。配札や値の違いは含みません。</small>
        {/if}
        {#if extra.length}<small class="muted">
            お手本にないルール　{extra.map((id) => systemRules[id].name).join('、')}
          </small>{/if}
      </div>
      <div class="spread">
        <div class="row">
          <input
            type="search"
            aria-label="基本ルールを探す"
            placeholder="名前・効果で探す"
            bind:value={query}
          />
          <select aria-label="基本ルールの分類" bind:value={group}>
            <option value="">すべての分類</option>
            {#each groups as g}<option value={g}>{g}</option>{/each}
          </select>
          <label class="check"><input type="checkbox" bind:checked={using} />選択中のみ</label>
        </div>
        <div class="row">
          <button
            class="icon"
            type="button"
            title="構成の変更を戻す"
            aria-label="構成の変更を戻す"
            disabled={!before.length}
            on:click={() => restore(true)}
          >
            <Undo2 size={18} />
          </button>
          <button
            class="icon"
            type="button"
            title="構成の変更をやり直す"
            aria-label="構成の変更をやり直す"
            disabled={!after.length}
            on:click={() => restore(false)}
          >
            <Redo2 size={18} />
          </button>
        </div>
      </div>
      {#if feedback}<small role="status">{feedback}</small>{/if}
      {#each warnings as warning}<p class="warning">{warning}</p>{/each}
      {#if !visible.length}
        <div class="row">
          <small>該当する基本ルールはありません。</small><button
            type="button"
            class="link"
            on:click={resetView}
          >
            全件を表示
          </button>
        </div>
      {/if}
      {#each groups as g}
        {@const members = visible.filter((id) => systemRules[id].group === g)}
        {#if members.length}
          <section class="group">
            <h4>{g}</h4>
            {#if g === '普通の大富豪' && !isClassic(config)}
              <small class="muted">
                普通の大富豪のルールを選ぶと「同じ数字の組」が入り、数の判定は外れます。
              </small>
            {:else if g === '数の判定' && isClassic(config)}
              <small class="muted">
                数のルールを入れると「普通の大富豪」の組とその効果は外れます。
              </small>
            {:else if g === '数の判定' && isRaw(config)}
              <small class="muted">
                1つでも加えると札を数として読み、複数枚のXに値を宣言します。
              </small>
            {/if}
            <div class="choices">
              {#each members as id (id)}
                {@const item = systemRules[id]}
                {@const replacement = config.modules.find((m) => m.replaces === id)}
                <div class="option" class:selected={selected.has(id)}>
                  <div class="spread">
                    <label class="check">
                      <input
                        type="checkbox"
                        checked={selected.has(id)}
                        aria-label={item.name}
                        on:change={(e) => choose(id, e.currentTarget.checked)}
                      />
                      <strong>{item.name}</strong>
                    </label>
                    {#if customize}
                      <div class="row">
                        {#if policies[id]}
                          <button
                            class="link"
                            type="button"
                            aria-label={item.name + 'の設定を変える例'}
                            on:click={() => customize?.(id, true)}
                          >
                            設定例
                          </button>
                        {:else if conditionTargets.includes(id)}
                          <button
                            class="link"
                            type="button"
                            aria-label={item.name + 'の条件を変える例'}
                            on:click={() => customize?.(id, true)}
                          >
                            条件例
                          </button>
                        {/if}
                        <button
                          class="link"
                          type="button"
                          aria-label={item.name + 'のコードを編集'}
                          on:click={() => customize?.(id)}
                        >
                          コード
                        </button>
                      </div>
                    {/if}
                  </div>
                  {#if replacement}<small class="accent">「{replacement.name}」で差し替え中</small>
                  {:else}<small class="muted">{item.description}</small>{/if}
                </div>
              {/each}
            </div>
          </section>
        {/if}
      {/each}
    </div>
  </details>
</section>

<style>
  .included {
    font-size: var(--sm);
  }
  .enabled {
    margin-top: 8px;
    gap: 4px 12px;
  }
  .enabled button {
    font-size: var(--sm);
    min-height: 32px;
  }
  .compose,
  .inner {
    gap: 12px;
  }
  .inner {
    padding-top: 12px;
  }
  .row input[type='search'] {
    width: min(176px, 100%);
  }
  select {
    width: auto;
    max-width: 100%;
  }
  .panel.stack {
    padding: 12px;
    gap: 8px;
  }
  .needed {
    padding-top: 8px;
  }
  .fill {
    margin-top: 8px;
    gap: 8px;
  }
  .needed button {
    font-size: 14px;
  }
  .choices {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(260px, 100%), 1fr));
    gap: 8px;
    margin-top: 8px;
  }
  .group h4 {
    font-size: 16px;
    margin: 0;
  }
  .option {
    padding: 8px;
    border-radius: var(--radius);
    border: 2px solid var(--line);
    min-width: 0;
  }
  .option.selected {
    background: var(--surface);
    border-color: var(--surface);
    border-left-color: var(--accent);
  }
  .option small {
    display: block;
    margin-top: 4px;
  }
  .option .spread {
    gap: 4px;
  }
  .option button {
    font-size: 14px;
  }
  .option .check {
    flex: 1;
    min-width: 0;
  }
</style>
