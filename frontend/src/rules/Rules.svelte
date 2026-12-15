<script lang="ts">
  import { onMount } from 'svelte'
  import { call } from '../app'
  import {
    modified,
    numbers,
    parameterList,
    preset,
    presets,
    switches,
    validateDraft,
    type Preset,
    type Settings,
    type Shared,
    type Module,
  } from './types'
  export let config: Settings = preset()
  export let expanded = false
  let shared: Shared[] = []
  let error = ''
  let selected = ''
  let extra = ''
  let details = expanded
  onMount(() => {
    void load()
  })
  async function load() {
    try {
      shared = await call<Shared[]>('rules.list')
      error = ''
    } catch (e) {
      error = (e as Error).message
    }
  }
  function reset(id: Preset) {
    config = preset(id)
    selected = ''
    if (id === 'extended') details = true
  }
  function use(id: string) {
    const saved = shared.find((r) => r.id === id)
    if (saved) {
      config = structuredClone(saved.settings)
      selected = saved.id
      details = true
    }
  }
  function modules(list: Shared[]) {
    const seen = new Set<string>()
    return list
      .flatMap((r) => r.settings.modules.map((m) => ({ m, author: r.author })))
      .filter(({ m }) => {
        if (seen.has(m.hash)) return false
        seen.add(m.hash)
        return true
      })
  }
  function change(next: Module[]) {
    config.modules = next
    config.params = Object.fromEntries(
      parameterList(config)
        .filter((p) => p.kind !== 'list')
        .map((p) => [
          p.key,
          Object.hasOwn(config.params, p.key) ? config.params[p.key] : p.default,
        ]),
    )
    config.lists = Object.fromEntries(
      parameterList(config)
        .filter((p) => p.kind === 'list' && p.key !== 'deck')
        .map((p) => [
          p.key,
          Object.hasOwn(config.lists ?? {}, p.key) ? config.lists[p.key] : (p.list ?? ''),
        ]),
    )
    config = { ...config }
    extra = ''
  }
  function add(hash: string) {
    const item = available.find(({ m }) => m.hash === hash)
    if (item) change([...config.modules, structuredClone(item.m)])
  }
  $: available = modules(shared).filter(
    ({ m }) => !config.modules.some((rule) => m.hash === rule.hash),
  )
  $: classic = config.preset === 'classic'
  $: changed = modified(config)
  $: invalid = validateDraft(config)
</script>

<section class="stack">
  <div class="spread">
    <h3>ルール</h3>
    {#if changed}
      <div class="row">
        <span class="tag">改変あり</span>
        <button class="link" on:click={() => reset(config.preset)}>初期値に戻す</button>
      </div>
    {:else}
      <span class="tag">公式</span>
    {/if}
  </div>
  <div class="form-grid">
    <label class="field">
      公式プリセット
      <select value={config.preset} on:change={(e) => reset(e.currentTarget.value as Preset)}>
        {#each Object.entries(presets) as [id, name]}
          <option value={id}>{name}</option>
        {/each}
      </select>
    </label>
    {#if shared.length}
      <label class="field">
        共有プリセット
        <select value={selected} on:change={(e) => use(e.currentTarget.value)}>
          <option value="" disabled>共有された設定から選ぶ</option>
          {#each shared as item}
            <option value={item.id}>{item.name} / {item.author}</option>
          {/each}
        </select>
      </label>
    {/if}
  </div>
  {#if error}<div class="row">
      <small class="error">{error}</small><button on:click={load}>再読み込み</button>
    </div>{/if}
  <p class="muted">
    {#if classic}
      全札を配り、ダイヤの3から始めます。8切り・3スペ返し・階段革命あり。
    {:else}
      {config.handSize}枚配り / {config.base}進数 / 誤宣言は{config.penalty === -1
        ? '出した枚数と同じ'
        : config.penalty + '枚'}
    {/if}
  </p>
  <details bind:open={details}>
    <summary>ルールの詳細</summary>
    <div class="stack inset">
      <div class="form-grid">
        {#each numbers as p}
          {#if !classic || p.key === 'decks' || p.key === 'jokers'}
            <label class="field">
              {p.label}
              <span class="measure">
                <input
                  type="number"
                  min={p.min}
                  max={p.max}
                  step="1"
                  bind:value={config[p.key]}
                />{p.unit}
              </span>
              {#if 'note' in p}<small class="muted">{p.note}</small>{/if}
            </label>
          {/if}
        {/each}
        {#if !classic}
          <label class="field">
            山札が尽きたら
            <select bind:value={config.refill}>
              <option value="fifo">捨て札を古い順に使う</option>
              <option value="shuffle">捨て札をシャッフル</option>
              <option value="none">補充しない</option>
            </select>
          </label>
        {/if}
      </div>
      <label class="field">
        1組の札のリスト
        <input class="number" bind:value={config.deck} spellcheck="false" maxlength="2048" />
        <small class="muted">カンマ区切りで入力します。4*A はAを4枚入れる指定です。</small>
      </label>
      {#if !classic}
        <fieldset>
          <legend>出せる数</legend>
          <div class="row">
            {#each [['prime', '素数'], ['semiprime', '半素数'], ['composite', '合成数']] as item}
              <label class="check">
                <input type="checkbox" value={item[0]} bind:group={config.allow} />{item[1]}
              </label>
            {/each}
          </div>
        </fieldset>
      {/if}
      <div class="checks">
        {#each switches as [key, label]}
          {#if !classic || key === 'lockPass' || key === 'firstWin' || key === 'openHands'}
            <label class="check"><input type="checkbox" bind:checked={config[key]} />{label}</label>
          {/if}
        {/each}
      </div>
      {#if invalid}<p class="error" role="alert">{invalid}</p>{/if}
    </div>
  </details>
  {#if config.modules.length || available.length || expanded}
    <div class="stack">
      <h3>名前付きルール</h3>
      {#each config.modules as m, i}
        <div class="spread">
          <div>
            <strong>{m.name}</strong> <small class="muted number">{m.hash.slice(0, 8)}</small>
          </div>
          <button on:click={() => change(config.modules.filter((_, j) => j !== i))}>外す</button>
        </div>
      {/each}
      {#if config.modules.length < 4 && available.length}
        <label class="field">
          ルールを追加
          <select value={extra} on:change={(e) => add(e.currentTarget.value)}>
            <option value="" disabled>共有ルールから選ぶ</option>
            {#each available as { m, author }}
              <option value={m.hash}>{m.name} / {author}</option>
            {/each}
          </select>
        </label>
      {:else if !config.modules.length}
        <small class="muted">「ルールを作る」で公開したルールを組み合わせられます。</small>
      {/if}
      {#each parameterList(config) as p}
        {@const value = Object.hasOwn(config.params, p.key) ? config.params[p.key] : p.default}
        {#if p.kind === 'integer'}
          <label class="field">
            {p.description}
            <input
              type="number"
              min={p.min}
              max={p.max}
              step="1"
              {value}
              on:input={(e) => (config.params[p.key] = e.currentTarget.valueAsNumber)}
            />
          </label>
        {:else if p.kind === 'list'}
          {#if p.key === 'deck'}
            <small class="muted">{p.description}は「1組の札のリスト」と共通です。</small>
          {:else}
            <label class="field">
              {p.description}
              <input
                class="number"
                spellcheck="false"
                maxlength="2048"
                value={Object.hasOwn(config.lists ?? {}, p.key) ? config.lists[p.key] : p.list}
                on:input={(e) =>
                  (config.lists = { ...config.lists, [p.key]: e.currentTarget.value })}
              />
              <small class="muted">カンマで区切り、4*A でAを4枚指定します。</small>
            </label>
          {/if}
        {:else if p.kind === 'boolean'}
          <label class="check">
            <input
              type="checkbox"
              checked={!!value}
              on:change={(e) => (config.params[p.key] = Number(e.currentTarget.checked))}
            />{p.description}
          </label>
        {:else if p.kind === 'choice'}
          <label class="field">
            {p.description}
            <select
              {value}
              on:change={(e) => (config.params[p.key] = Number(e.currentTarget.value))}
            >
              {#each p.options || [] as choice, i}<option value={i}>{choice}</option>{/each}
            </select>
          </label>
        {:else}
          <fieldset>
            <legend>{p.description}</legend>
            <div class="row">
              {#each p.kind === 'cards' ? Array.from('A23456789TJQKX') : p.options || [] as choice, i}
                <label class="check">
                  <input
                    type="checkbox"
                    checked={!!(value & (1 << i))}
                    on:change={() => (config.params[p.key] = value ^ (1 << i))}
                  />{choice}
                </label>
              {/each}
            </div>
          </fieldset>
        {/if}
      {/each}
    </div>
  {/if}
</section>

<style>
  .inset {
    padding-top: 16px;
  }
  .measure {
    display: grid;
    grid-template-columns: 1fr auto;
    align-items: center;
    gap: 8px;
    font-weight: 400;
  }
  .checks {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(220px, 100%), 1fr));
    gap: 8px;
  }
  .check {
    min-height: 32px;
  }
  .muted {
    font-weight: 400;
    font-size: var(--sm);
  }
</style>
