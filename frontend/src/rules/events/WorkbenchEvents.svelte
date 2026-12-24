<script lang="ts">
  import { Plus } from 'lucide-svelte'
  import { tick } from 'svelte'
  import RuleOrder from './RuleOrder.svelte'
  import EntryButtons from './EntryButtons.svelte'
  import Identifier from './Identifier.svelte'
  import type { Data, Provider } from './preset-editor'

  export let p: Data
  export let events: Record<string, string>
  export let event: string
  export let placements: { id: string; rule: string; version: string }[]
  export let usedFiles: string[]
  export let unplaced: string[]
  export let providers: Provider[]
  export let set: (row: Data, key: string, value: unknown) => void
  export let move: (list: unknown[], i: number, to: number) => void
  export let edit: (id: string, offset?: number) => void
  export let register: (id: string) => void
  export let rename: (old: string, id: string) => void
  export let remove: (id: string, keepFile?: boolean) => void

  let list: HTMLElement
  let detail: HTMLElement
  $: order = (p.events[event] ?? []) as string[]

  async function showDetail() {
    await tick()
    if (!detail) return
    const top = detail.getBoundingClientRect().top
    if (top < 0 || top > window.innerHeight - 160) {
      detail.focus({ preventScroll: true })
      detail.scrollIntoView({ block: 'start' })
    }
  }
  function backToList() {
    const active = list?.querySelector<HTMLButtonElement>('button[aria-pressed="true"]')
    active?.focus({ preventScroll: true })
    active?.scrollIntoView({ block: 'center' })
  }
</script>

<div class="split">
  <section class="stack" bind:this={list}>
    <h2>実行のタイミング</h2>
    <div class="choices">
      {#each Object.entries(events) as [id, label]}
        <button
          aria-pressed={event === id}
          on:click={() => {
            event = id
            void showDetail()
          }}
        >
          <span>{label}<small>{id}</small></span>
          <span class="num">{p.events[id]?.length ?? 0}</span>
        </button>
      {/each}
    </div>
  </section>
  <section class="stack detail" tabindex="-1" bind:this={detail}>
    <div class="row">
      <h2>ルールの実行順</h2>
      <span class="tag">{events[event]}</span>
      <button class="link back" on:click={backToList}>一覧へ</button>
    </div>
    {#if event === 'onPlay'}
      <small class="muted">
        上から順に判定し、accept または reject で打ち切ります。return だけなら次に進みます。
      </small>
    {/if}
    {#key event}
      <RuleOrder {order} rules={placements} move={(from, to) => move(order, from, to)} {edit} />
    {/key}
    <div class="row register">
      {#each providers.filter((x) => x.fn === event) as x}
        <button disabled={order.length >= 32} on:click={() => register(x.id)}>
          <Plus size={16} />{x.id}.ts を{order.includes(x.id) ? '再度登録' : '登録'}
        </button>
      {/each}
    </div>
    <slot name="addRule" />
  </section>
</div>
<details>
  <summary>ルールの配置（{placements.length}件）</summary>
  {#each placements as r, i}
    <div class="row add step">
      <Identifier
        label="ルールID"
        value={r.id}
        used={usedFiles}
        change={(v) => rename(r.id, v)}
      />
      <label class="field">
        ルール名 <input value={r.rule} on:change={(e) => set(r, 'rule', e.currentTarget.value)} />
      </label>
      <label class="field">
        版 <input value={r.version} on:change={(e) => set(r, 'version', e.currentTarget.value)} />
      </label>
      <EntryButtons
        label={r.id + 'の配置'}
        index={i}
        count={placements.length}
        move={(to) => (to < 0 ? remove(r.id, true) : move(placements, i, to))}
      />
    </div>
  {/each}
  <div class="row register">
    {#each unplaced as id}
      <button on:click={() => set(p, 'rules', [...placements, { id, rule: id, version: 'v1' }])}>
        <Plus size={16} />{id}.ts を配置
      </button>
    {/each}
  </div>
</details>
<section class="stack">
  <h2>共通関数の提供元</h2>
  <div class="bindings">
    {#each Object.entries(p.functions) as [fn, id]}
      <div class="spread step">
        <label class="field">
          {fn}
          <select
            value={String(id)}
            on:change={(e) => set(p.functions, fn, e.currentTarget.value)}
          >
            {#each providers.filter((x) => x.fn === fn) as x}
              <option value={x.id}>{x.id}.ts</option>
            {/each}
          </select>
        </label>
        <button on:click={() => set(p.functions, fn, null)}>外す</button>
      </div>
    {/each}
  </div>
  <div class="row register">
    {#each providers.filter((x) => !(x.fn in events) && !p.functions[x.fn]) as x}
      <button on:click={() => set(p.functions, x.fn, x.id)}>
        <Plus size={16} />{x.fn}（{x.id}.ts）
      </button>
    {/each}
  </div>
</section>

<style>
  .split {
    display: flex;
    flex-wrap: wrap;
    gap: 24px;
    align-items: flex-start;
  }
  .split > :first-child {
    flex: 1 1 14rem;
  }
  .back {
    display: none;
  }
  .detail {
    flex: 2 1 22rem;
    scroll-margin-top: 16px;
  }
  .choices {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(12rem, 100%), 1fr));
    gap: 4px;
  }
  .choices button {
    text-align: start;
    justify-content: space-between;
    border-color: transparent;
    background: var(--surface);
    padding: 8px 12px;
  }
  .choices small {
    display: block;
    font-weight: 400;
    color: var(--muted);
    letter-spacing: 0;
  }
  .choices button[aria-pressed='true'] {
    border-color: var(--accent);
    color: var(--accent);
    background: var(--subtle);
  }
  .bindings {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(15rem, 100%), 1fr));
    gap: 0 24px;
  }
  .bindings .step {
    align-items: end;
    gap: 8px;
  }
  .bindings label {
    flex: 1 1 9rem;
  }
  .step {
    padding: 12px 0;
    border-bottom: 2px solid var(--line);
    overflow-wrap: anywhere;
  }
  .register:empty {
    display: none;
  }
  .add {
    align-items: end;
  }
  .add label {
    flex: 1 1 10rem;
  }
  @media (max-width: 767px) {
    .back {
      display: inline-flex;
      margin-left: auto;
    }
  }
</style>
