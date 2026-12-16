<script lang="ts">
  import Card from '../../Card.svelte'
  import type { EventView, Form, Field } from './types'
  export let view: EventView
  export let seat: number
  export let act: (form: Form) => Promise<unknown>
  export let preview: (form: Form) => Promise<unknown>
  export let busy = false
  function empty(id: string): Form {
    return { id, cards: {}, rows: {}, values: {}, declarations: {} }
  }
  let input = empty(view.actions.find((a) => a.inputs.length)?.id ?? 'play')
  let target = 'cards'
  $: hand = view.hands[seat] ?? []
  $: used = Object.values(input.cards).flat()
  $: fields = view.actions.find((a) => a.id === input.id)?.inputs ?? []
  $: selected =
    fields.find((f) => f.name === target && f.type === 'cards') ??
    fields.find((f) => f.type === 'cards')
  $: controls = view.actions.filter((a) => a.inputs.length)
  function symbol(id: number) {
    return hand.find((c) => c.id === id)?.card ?? '?'
  }
  function decl(f: Field, id: number) {
    return f.declaration && '0A23456789TJQKX'.indexOf(symbol(id)[0]) === f.declaration.rank
      ? f.declaration
      : null
  }
  function update() {
    input = { ...input }
    for (const id of Object.keys(input.declarations))
      if (!Object.values(input.cards).flat().includes(+id)) delete input.declarations[+id]
    void preview(input)
  }
  function choose(id: number | null) {
    if (id == null || !selected) return
    const existing = Object.keys(input.cards).find((k) => input.cards[k].includes(id))
    if (existing) input.cards[existing] = input.cards[existing].filter((c) => c !== id)
    else {
      const arr = input.cards[selected.name] ?? []
      if (arr.length >= (selected.max ?? 128)) return
      input.cards[selected.name] = [...arr, id]
    }
    update()
  }
  function row(f: Field, n: number) {
    const k = f.name
    input.rows[k] = n
    if (n < (f.rows ?? 0)) {
      for (const dict of [input.cards, input.values])
        for (const name of Object.keys(dict))
          if (name.startsWith(k + '.' + n + '.')) delete dict[name]
      target = 'cards'
    } else
      target =
        k + '.' + (n - 1) + '.' + (f.fields?.find((field) => field.type === 'cards')?.name ?? '')
    update()
  }
  function options(f: Field) {
    if (f.type === 'player')
      return view.names
        .map((label, value) => ({ label, value }))
        .filter((o) => view.players[o.value].active && o.value !== seat)
    return (f.options ?? []).map((o) =>
      typeof o === 'number' ? { label: String(o), value: o } : o,
    )
  }
  function send(id: string) {
    if (id !== input.id && view.actions.find((a) => a.id === id)?.inputs.length) {
      input = empty(id)
      target = 'cards'
      update()
      return
    }
    const payload = input.id === id ? structuredClone(input) : empty(id)
    // A conditional input may have disappeared while the user was editing.
    const visible = new Set(fields.map((f) => f.name))
    for (const dict of [payload.cards, payload.values, payload.rows]) {
      for (const key of Object.keys(dict)) if (!visible.has(key)) delete dict[key]
    }
    for (const key of Object.keys(payload.declarations)) {
      if (!fields.some((f) => payload.cards[f.name]?.includes(+key) && decl(f, +key)))
        delete payload.declarations[+key]
    }
    void act(payload)
  }
  $: lines = view.log.reduce((lines: string[], m, i) => {
    const prev = view.log[i - 1]
    if (prev?.seat === m.seat && prev.turn === m.turn && prev.joinNext)
      lines[lines.length - 1] += m.text
    else lines.push(view.names[m.seat] + ':' + m.text)
    return lines
  }, [])
  function downloadLog() {
    const url = URL.createObjectURL(
      new Blob([lines.join('\n') + '\n'], { type: 'text/plain;charset=utf-8' }),
    )
    const link = document.createElement('a')
    link.href = url
    link.download = '数譜.txt'
    link.click()
    setTimeout(() => URL.revokeObjectURL(url), 1000)
  }
</script>

<div class="stack">
  <div class="spread">
    <strong aria-live="polite">
      {view.ranks.length ? '終局' : view.names[view.turn] + 'の手番'}
    </strong>
    {#each view.displays.filter((d) => d.position === 'game') as d}<strong>
        {d.label ?? ''}
        {d.value ?? ''}
      </strong>{/each}
    <span>山札 {view.deck.length}枚　捨て札 {view.discard.length}枚</span>
  </div>
  {#if view.seriesFinished}<strong>連戦終了</strong>{/if}
  <div class="row">
    {#each view.names as name, i}
      {@const p = view.players[i]}
      <span class:turn={!view.ranks.length && view.turn === i}>
        {name}{i === seat ? '（自分）' : ''}　{p.place
          ? p.place + '位'
          : p.left
            ? '退出'
            : view.hands[i].length + '枚'}
        {#if view.seriesRanks?.[i]}　総合{view.seriesRanks[i]}位{/if}
        {#each view.displays.filter((d) => d.position === 'player' && d.seat === i) as d}{d.label ??
            ''}
          {d.value ?? ''}{/each}
        {#if seat !== i}{#each view.hands[i].filter((c) => c.card !== '?') as c}<Card
              card={c.card}
              size={32}
            />{/each}{/if}
      </span>
    {/each}
  </div>
  <section class="pile stack" aria-label="場">
    {#each view.displays.filter((d) => d.position === 'field') as d}<strong>
        {d.label ?? ''}
        {d.value ?? ''}
      </strong>{/each}
    <div class="row">
      {#each view.field as play, i}
        <div class="cards">
          {#each play.cards as card, j}<span>
              <Card
                {card}
                size={i === view.field.length - 1 ? 48 : 32}
              />{#if play.declarations[j] != null}＝{play.declarations[j]}{/if}
            </span>{/each}
        </div>
      {:else}<span>場は空です</span>{/each}
    </div>
  </section>
  {#if view.deck.some((c) => c !== '?')}
    <details>
      <summary>山札の順番</summary>
      <div class="cards">
        {#each view.deck as card}<Card {card} size={36} />{/each}
      </div>
    </details>
  {/if}
  {#if view.discard.length}
    <details>
      <summary>捨て札を見る</summary>
      <div class="cards">
        {#each view.discard as card}<Card {card} size={36} />{/each}
      </div>
    </details>
  {/if}
  {#if seat >= 0}
    <section aria-label="手札" class="stack">
      {#each view.displays.filter((d) => d.position === 'hand') as d}<strong>
          {d.label ?? ''}
          {d.value ?? ''}
        </strong>{/each}
      <div class="cards hand">
        {#each hand as c}
          {#if selected}
            <button
              class="pick"
              disabled={busy}
              aria-pressed={used.includes(c.id!)}
              on:click={() => choose(c.id)}
            >
              <Card card={c.card} size={44} selected={used.includes(c.id!)} />
            </button>
          {:else}<Card card={c.card} size={44} />{/if}
        {/each}
      </div>
    </section>
  {/if}
  {#if controls.length > 1}
    <div class="row">
      {#each controls as a}<button
          aria-pressed={input.id === a.id}
          disabled={busy}
          on:click={() => {
            input = empty(a.id)
            target = 'cards'
            update()
          }}
        >
          {a.label}の入力
        </button>{/each}
    </div>
  {/if}
  {#each fields as f}
    <div class="row">
      {#if f.type === 'repeat'}
        <button
          disabled={busy || (f.rows ?? 0) >= (f.max ?? 128)}
          on:click={() => row(f, (f.rows ?? 0) + 1)}
        >
          {f.label ?? f.name}を追加
        </button>
        {#if f.rows}<button disabled={busy} on:click={() => row(f, (f.rows ?? 0) - 1)}>
            最後の行を削除
          </button>{/if}
      {:else if f.type === 'cards'}
        <button
          class:chosen={selected === f}
          aria-pressed={selected === f}
          on:click={() => (target = f.name)}
        >
          {f.label ?? f.name}　{input.cards[f.name]?.length ?? 0}枚
        </button>
        {#each input.cards[f.name] ?? [] as id}
          {@const declare = decl(f, id)}
          <button
            class="pick"
            aria-label={symbol(id) + 'を外す'}
            disabled={busy}
            on:click={() => choose(id)}
          >
            <Card card={symbol(id)} size={36} />
          </button>
          {#if declare}
            <label>
              宣言<select
                disabled={busy}
                value={input.declarations[id] ?? ''}
                on:change={(e) => {
                  if (e.currentTarget.value === '') delete input.declarations[id]
                  else input.declarations[id] = +e.currentTarget.value
                  update()
                }}
              >
                <option value="">選択</option>
                {#each Array.from({ length: Math.min(256, declare.max - declare.min + 1) }, (_, i) => i + declare.min) as n}<option
                    value={n}
                  >
                    {n}
                  </option>{/each}
              </select>
            </label>
          {/if}
        {/each}
      {:else if f.type === 'player' || f.type === 'select'}
        <label>
          {f.label ?? f.name}<select
            disabled={busy}
            value={input.values[f.name] ?? ''}
            on:change={(e) => {
              if (e.currentTarget.value === '') delete input.values[f.name]
              else input.values[f.name] = +e.currentTarget.value
              update()
            }}
          >
            <option value="">選択</option>
            {#each options(f) as o}<option value={o.value}>{o.label}</option>{/each}
          </select>
        </label>
      {:else if f.type === 'checkbox'}
        <label>
          <input
            type="checkbox"
            disabled={busy}
            checked={!!input.values[f.name]}
            on:change={(e) => {
              input.values[f.name] = +e.currentTarget.checked
              update()
            }}
          />{f.label ?? f.name}
        </label>
      {:else}
        <label>
          {f.label ?? f.name}<input
            type="number"
            min={f.min}
            max={f.max}
            value={input.values[f.name]}
            on:change={(e) => {
              if (!e.currentTarget.value) delete input.values[f.name]
              else input.values[f.name] = e.currentTarget.valueAsNumber
              update()
            }}
          />
        </label>
      {/if}
    </div>
  {/each}
  <div class="row" aria-live="polite">
    {#each view.displays.filter((d) => d.position === 'actions') as d}<strong>
        {d.label ?? ''}
        {d.value ?? ''}
      </strong>{/each}
    {#each view.actions as a, i}
      <button
        class:primary={i === 0}
        disabled={busy || !a.enabled || (a.id === 'play' && !input.cards.cards?.length)}
        on:click={() => send(a.id)}
      >
        {a.label ?? a.id}
      </button>
    {/each}
    {#if used.length}<button
        disabled={busy}
        on:click={() => {
          input = empty(input.id)
          target = 'cards'
          update()
        }}
      >
        選び直す
      </button>{/if}
  </div>
  {#if lines.length}
    <details open>
      <summary>数譜</summary>
      <div class="num lines">
        {#each [...lines].reverse() as line}<div>{line}</div>{/each}
      </div>
      <button on:click={downloadLog}>数譜を書き出す</button>
    </details>
  {/if}
</div>

<style>
  .cards {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    align-items: center;
  }
  .hand {
    padding-block: 8px;
  }
  .pile {
    background: var(--accent-fill);
    color: var(--on-accent);
    padding: 16px;
    border-radius: var(--large-radius);
    min-height: 8rem;
  }
  button.pick {
    display: inline-flex;
    background: none;
    border: 0;
    padding: 0;
    min-width: 0;
    min-height: 0;
  }
  .pick:disabled {
    opacity: 1;
  }
  .chosen,
  .turn {
    color: var(--accent);
    font-weight: 700;
  }
  .chosen {
    border-color: var(--accent);
  }
  .lines {
    max-height: 14rem;
    overflow: auto;
    white-space: nowrap;
  }
</style>
