<script lang="ts">
  import { onMount } from 'svelte'
  import { call, me } from '../app'
  import { drafts } from './drafts'
  import Deck from './Deck.svelte'
  import { ArrowUp, ArrowDown } from 'lucide-svelte'
  import builtins from './builtins.json'
  import { starters } from './starters'
  import { ruleDescription } from '../play/setup'
  import {
    modified,
    moduleKey,
    numbers,
    parameterList,
    preset,
    presets,
    switches,
    validateDraft,
    withModules,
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
  $: personal = drafts($me.id).flatMap((d) =>
    d.project.kind === 'preset' && !validateDraft(d.project.settings)
      ? [{ name: d.name, settings: d.project.settings }]
      : [],
  )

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
  function modules(list: Shared[], chosen: Module[]) {
    const seen = new Set(chosen.map(moduleKey))
    const bundled = (builtins as Module[]).map((m) => ({ m, author: '' }))
    const user = list.flatMap((r) => r.settings.modules.map((m) => ({ m, author: r.author })))
    return [...bundled, ...user].filter(({ m }) => {
      const key = moduleKey(m)
      if (seen.has(key)) return false
      seen.add(key)
      return true
    })
  }
  function change(next: Module[]) {
    config = withModules(config, next)
  }
  function add(select: HTMLSelectElement) {
    const item = available[Number(select.value)]
    select.value = ''
    if (item && config.modules.length < 4) change([...config.modules, structuredClone(item.m)])
  }
  function move(i: number, to: number) {
    const list = config.modules.slice()
    list.splice(to, 0, ...list.splice(i, 1))
    change(list)
  }
  $: available = modules(shared, config.modules)
  $: classic = config.preset === 'classic'
  $: changed = modified(config)
  $: parameters = parameterList(config)
  $: invalid = validateDraft(config)
  $: needsOpen =
    !config.openHands &&
    config.modules.some((m) =>
      builtins.some(
        (b) =>
          b.hash === m.hash &&
          ['2対2で味方の手札だけ公開', '観戦者には手札を伏せる'].includes(b.name),
      ),
    )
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
    {#if !expanded}
      <label class="field">
        組み合わせ例
        <select
          on:change={(e) => {
            config = structuredClone(starters[Number(e.currentTarget.value)].settings)
            selected = ''
            e.currentTarget.value = ''
            details = true
          }}
        >
          <option value="" selected disabled>遊び方から選ぶ</option>
          {#each starters as item, i}<option value={i}>{item.name}</option>{/each}
        </select>
      </label>
    {/if}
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
    {#if personal.length && !expanded}
      <label class="field">
        端末の下書き
        <select
          on:change={(e) => {
            config = structuredClone(personal[Number(e.currentTarget.value)].settings)
            selected = ''
            e.currentTarget.value = ''
            details = true
          }}
        >
          <option value="" selected disabled>未公開のプリセットを使う</option>
          {#each personal as item, i}<option value={i}>{item.name}</option>{/each}
        </select>
        <small class="muted">部屋に保存すると、参加者と観戦者も設定を確認できます。</small>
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
      <Deck bind:config />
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
          <div class="row">
            {#if config.modules.length > 1}
              <button
                class="icon"
                disabled={i === 0}
                aria-label={m.name + 'を上へ'}
                on:click={() => move(i, i - 1)}
              >
                <ArrowUp size={16} />
              </button>
              <button
                class="icon"
                disabled={i === config.modules.length - 1}
                aria-label={m.name + 'を下へ'}
                on:click={() => move(i, i + 1)}
              >
                <ArrowDown size={16} />
              </button>
            {/if}
            <button on:click={() => change(config.modules.filter((_, j) => j !== i))}>外す</button>
          </div>
        </div>
        {#if ruleDescription(m)}
          <small class="muted">{ruleDescription(m)}</small>
        {/if}
      {/each}
      {#if config.modules.length < 4 && available.length}
        <label class="field">
          ルールを追加
          <select on:change={(e) => add(e.currentTarget)}>
            <option value="" disabled selected>組み合わせるルールを選ぶ</option>
            <optgroup label="すぐに使えるルール">
              {#each available as { m, author }, i}
                {#if !author}<option value={i}>{m.name}</option>{/if}
              {/each}
            </optgroup>
            {#if available.some((item) => item.author)}
              <optgroup label="共有ルール">
                {#each available as { m, author }, i}
                  {#if author}<option value={i}>{m.name} / {author}</option>{/if}
                {/each}
              </optgroup>
            {/if}
          </select>
        </label>
      {/if}
      {#if config.modules.length}
        <small class="muted">
          最大4つまで、上から順に判定します。名前の横の8文字はルールの版を示します。
        </small>
      {/if}
      {#if needsOpen}
        <small>手札の限定公開を使うには、ルールの詳細で「オープン戦」を有効にしてください。</small>
      {/if}
      {#each parameters as p}
        {@const owners = config.modules.filter((m) => m.params.some((item) => item.key === p.key))}
        {#if owners.length > 1}
          <small class="muted">
            「{p.description}」は{owners.map((m) => '「' + m.name + '」').join('と')}で共通です。
          </small>
        {/if}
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
  {#if invalid}<p class="error" role="alert">{invalid}</p>{/if}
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
