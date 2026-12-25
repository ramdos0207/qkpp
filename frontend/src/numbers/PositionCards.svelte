<script lang="ts">
  import { Undo2, Redo2, ArrowLeft, ArrowRight } from '@lucide/svelte'
  import { prefs } from '../app'
  import { cardsOnly } from '../play/mode'
  import Card from '../Card.svelte'
  import PositionDealer from './PositionDealer.svelte'
  import { ranks, label } from './notation'
  import {
    countCards,
    clearsOnJoker,
    editZone,
    fieldNumber,
    noCpuTurnLabel,
    parse,
    raw,
    relocate,
    replaceZone,
    slots,
    zones,
    zoneName,
    type Content,
    type Placement,
    type Zone,
    type Place,
  } from './position'

  interface Props {
    value: Content
    dealing: boolean
  }

  let { value = $bindable(), dealing = $bindable() }: Props = $props()
  const suits = [
    ['', '指定なし'],
    ['s', 'スペード'],
    ['h', 'ハート'],
    ['d', 'ダイヤ'],
    ['c', 'クラブ'],
  ]
  let suit = $state('')
  let target: Zone = $state(0)
  let source: Zone = $state(0)
  let destination: Zone = $state('deck')
  let picked: number[] = $state([])
  let editing: Zone | null = $state(null)
  let undo: Placement[] = $state([])
  let redo: Placement[] = $state([])
  let cpuHand = ''
  let notice = $state('')
  let error = $state('')
  const places = $derived(zones(value))
  const total = $derived(countCards(value))
  const display = $derived(fieldNumber(value))
  const table = $derived(parse(value.field))
  const showXs = $derived(table.length > 1 && table.includes('X') && !cardsOnly(value.settings))
  const prompt = (zone: Zone, own: number) =>
    typeof zone === 'number'
      ? (zone === own ? '自分' : 'CPU') + 'の手札（' + zoneName(zone) + '）'
      : zone === 'deck'
        ? '山札（左から引く順）'
        : '場にある札'

  function snapshot(): Placement {
    const { hands, deck, field, turn, seat, own, revolution, jokers, noCpuTurn } = value
    return { hands: hands.slice(), deck, field, turn, seat, own, revolution, jokers, noCpuTurn }
  }
  function change(next: Partial<Placement>, message = '', batch = false) {
    if (!batch) undo = [snapshot(), ...undo.slice(0, 49)]
    redo = []
    apply(next, message)
  }
  function apply(next: Partial<Placement>, message: string) {
    if (next.noCpuTurn && !value.noCpuTurn) cpuHand = value.hands[1 - value.own]
    value = { ...value, ...next }
    if (!zones(value).includes(target)) target = 0
    picked = []
    error = ''
    notice = message
  }
  function toggleCpu(noCpuTurn: boolean) {
    change({
      noCpuTurn,
      hands: [value.hands[value.own], noCpuTurn ? '' : cpuHand],
      own: 0,
      turn: 0,
      seat: 1,
    })
  }
  function restore(forward: boolean) {
    const queue = forward ? redo : undo
    if (!queue.length) return
    if (forward) {
      undo = [snapshot(), ...undo]
      redo = redo.slice(1)
    } else {
      redo = [snapshot(), ...redo]
      undo = undo.slice(1)
    }
    apply(queue[0], forward ? '変更をやり直しました。' : '1つ前の配置に戻しました。')
  }
  function edit(zone: Zone, text: string) {
    change(editZone(value, zone, text), '', editing === zone)
    editing = zone
  }
  function select(zone: Zone, i: number) {
    error = notice = ''
    if (source !== zone || !picked.length) {
      source = zone
      destination = zone === 'deck' ? value.turn : 'deck'
      picked = []
    }
    picked = picked.includes(i) ? picked.filter((n) => n !== i) : [...picked, i]
  }
  function add(rank: string) {
    try {
      const cards = slots(value, target)
      const card = rank + (rank === 'X' ? '' : suit)
      change(
        replaceZone(value, target, [...cards, { card }]),
        zoneName(target) + 'に追加しました。',
      )
    } catch (e) {
      error = (e as Error).message
    }
  }
  function move(to: Zone | null, place: Place = 'last') {
    try {
      const output = relocate(value, source, picked, to, place)
      const count = picked.length + '枚'
      change(
        output.layout,
        to === source
          ? '並びを変更しました。'
          : to === null
            ? count + 'を削除しました。'
            : zoneName(to) + 'に' + count + 'を移しました。',
      )
      if (to === source) picked = output.picked
    } catch (e) {
      error = (e as Error).message
    }
  }
  function setTurn(turn: number) {
    change({ turn, seat: value.seat === turn ? value.turn : value.seat })
  }
  // Renumber the two seats together with the field's owner, player and turn.
  function swap() {
    change(
      {
        hands: [value.hands[1], value.hands[0]],
        seat: 1 - value.seat,
        turn: 1 - value.turn,
        own: 1 - value.own,
      },
      '第1席と第2席を入れ替えました。',
    )
    if (typeof target === 'number') target = 1 - target
  }
  function removeSeat() {
    const hands = value.hands.slice(0, -1)
    const turn = value.turn >= hands.length ? 0 : value.turn
    const seat = value.seat >= hands.length || value.seat === turn ? (turn ? 0 : 1) : value.seat
    change(
      { hands, turn, seat, own: value.own >= hands.length ? 0 : value.own },
      '最後の席を外しました。',
    )
  }
</script>

{#snippet cpuRule()}
  <label class="check">
    <input
      type="checkbox"
      checked={value.noCpuTurn}
      onchange={(e) => toggleCpu(e.currentTarget.checked)}
    />{noCpuTurnLabel}
  </label>
  {#if value.noCpuTurn}
    <small>CPUの手札は使いません。</small>
  {/if}
{/snippet}

<section class="stack">
  <div class="spread">
    <h3>札の配置　<span class="number">計{total}枚</span></h3>
    <div class="row">
      <button disabled={!undo.length} onclick={() => restore(false)} title="札の配置を1つ戻す">
        <Undo2 size={16} aria-hidden="true" />元に戻す
      </button>
      <button disabled={!redo.length} onclick={() => restore(true)}>
        <Redo2 size={16} aria-hidden="true" />やり直す
      </button>
    </div>
  </div>
  <PositionDealer {value} bind:dealing place={change} />
  <section class="palette stack" aria-label="札を選んで追加">
    <div class="form-grid">
      <label class="field">
        追加先
        <select bind:value={target}>
          {#each places as z}<option value={z}>{zoneName(z)}</option>{/each}
        </select>
      </label>
      <label class="field">
        スート
        <select bind:value={suit}>
          {#each suits as [key, name]}<option value={key}>{name}</option>{/each}
        </select>
      </label>
    </div>
    <div class="row rank-list">
      {#each ranks as c}
        <button
          class="bare"
          onclick={() => add(c)}
          aria-label={zoneName(target) +
            'に' +
            (c === 'X' ? 'ジョーカー' : label(c, $prefs.notation === 'numbers')) +
            'を追加'}
        >
          <Card card={c + (c === 'X' ? '' : suit)} size={40} />
        </button>
      {/each}
    </div>
  </section>
  <small class="muted">
    直接入力は A・2〜9・T・J・Q・K・X、スートは末尾に s・h・d・c
    を付けます。配置した札を選ぶと、選んだ順で移動できます。
  </small>
  {#if notice}<small role="status">{notice}</small>{/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}

  {#each places as zone (zone)}
    {@const text = raw(value, zone)}
    {@const cards = parse(text)}
    {@const active = picked.length > 0 && source === zone}
    {#if zone === 0 && value.hands.length === 2 && value.own === 1}
      {@render cpuRule()}
    {/if}
    <div class="zone" class:active>
      <div class="spread">
        <label for={'cards-' + zone}>{prompt(zone, value.own)}</label>
        <div class="row">
          {#if value.turn === zone}<b class="accent">手番</b>{/if}
          {#if zone === 'field' && display}<strong class="number">{display}</strong>{/if}
          <small class="number">{cards.length}枚</small>
        </div>
      </div>
      <input
        id={'cards-' + zone}
        maxlength={zone === 'deck' ? 4096 : 768}
        class="number"
        spellcheck="false"
        value={text}
        placeholder={zone === 'field' ? '空欄で空の場' : zone === 'deck' ? '例　23' : '例　573'}
        onfocus={() => (target = zone)}
        oninput={(e) => edit(zone, e.currentTarget.value)}
        onblur={() => (editing = null)}
      />
      {#if text.trim() && !cards.length}
        <small class="error">札を読めません。10〜13には T・J・Q・K を使ってください。</small>
      {:else if cards.length}
        <div class="row cards" role="group" aria-label={zoneName(zone) + 'の札'}>
          {#each cards as card, i}
            {@const selected = active && picked.includes(i)}
            <button
              class="bare"
              onclick={() => select(zone, i)}
              aria-pressed={selected}
              title={zoneName(zone) + 'の' + (i + 1) + '枚目'}
            >
              <Card {card} size={44} {selected} />
              {#if selected}<span class="number order">{picked.indexOf(i) + 1}</span>{/if}
            </button>
          {/each}
        </div>
      {/if}
      {#if active}
        <div class="tools stack">
          <div class="spread">
            <b>{picked.length}枚選択中</b>
            <div class="row">
              <button class="link" onclick={() => (picked = cards.map((_, j) => j))}>
                全選択
              </button>
              <button class="link" onclick={() => (picked = [])}>選択を解除</button>
            </div>
          </div>
          <div class="row">
            <button onclick={() => move(source, 'first')}>先頭へ</button>
            <button aria-label="1つ前へ" onclick={() => move(source, 'before')}>
              <ArrowLeft size={16} />
            </button>
            <button aria-label="1つ後ろへ" onclick={() => move(source, 'after')}>
              <ArrowRight size={16} />
            </button>
            <button onclick={() => move(source)}>末尾へ</button>
          </div>
          <div class="row move">
            <label class="field">
              移動先
              <select bind:value={destination}>
                {#each places.filter((z) => z !== source) as z}<option value={z}>
                    {zoneName(z)}
                  </option>{/each}
              </select>
            </label>
            <button class="primary" onclick={() => move(destination)}>移す</button>
            {#if destination === 'deck'}<button onclick={() => move(destination, 'first')}>
                先頭に移す
              </button>{/if}
            <button class="danger" onclick={() => move(null)}>削除</button>
          </div>
        </div>
      {/if}
    </div>
    {#if zone === 0 && value.hands.length === 2 && value.own === 0}
      {@render cpuRule()}
    {/if}
  {/each}

  {#if showXs}
    <label class="field">
      X の値（左からカンマ区切り）
      <input
        value={value.jokers}
        placeholder="例　0,13"
        oninput={(e) => change({ jokers: e.currentTarget.value })}
      />
    </label>
    {#if !display}<small class="error">
        Xの値を0〜13で指定してください。先頭は0にできません。
      </small>{/if}
  {/if}
  {#if clearsOnJoker(value)}
    <div class="stack panel">
      <p>Xの1枚出しでは、相手の手番を挟まずに場が流れます。</p>
      <div>
        <button
          onclick={() =>
            change(
              value.noCpuTurn
                ? { field: '', jokers: '' }
                : { field: '', jokers: '', turn: value.seat, seat: value.turn },
              '場を流しました。',
            )}
        >
          {value.noCpuTurn ? '場を空にする' : '場を流して出した席の手番にする'}
        </button>
      </div>
    </div>
  {/if}
  <div class="form-grid">
    {#if !value.noCpuTurn}
      <label class="field">
        手番
        <select value={value.turn} onchange={(e) => setTurn(Number(e.currentTarget.value))}>
          {#each value.hands as _, i}<option value={i}>{zoneName(i)}</option>{/each}
        </select>
      </label>
    {/if}
    {#if value.field && !value.noCpuTurn}
      <label class="field">
        最後に出した席
        <select
          value={value.seat}
          onchange={(e) => change({ seat: Number(e.currentTarget.value) })}
        >
          {#each value.hands as _, i}<option value={i} disabled={i === value.turn}>
              {zoneName(i)}
            </option>{/each}
        </select>
      </label>
    {/if}
    <label class="check">
      <input
        type="checkbox"
        checked={value.revolution}
        onchange={(e) => change({ revolution: e.currentTarget.checked })}
      />革命中
    </label>
  </div>
  <div class="row">
    {#if !value.noCpuTurn}
      <button
        disabled={value.hands.length >= 16}
        onclick={() => change({ hands: [...value.hands, ''] })}
      >
        席を追加
      </button>
      {#if value.hands.length >= 16}<small>自分を含めて16人までです。</small>{/if}
      {#if value.hands.length > 2}
        <button onclick={removeSeat}>最後の席を外す</button>
      {:else}
        <button onclick={swap}>席を入れ替える</button>
      {/if}
    {/if}
    <button
      class="link"
      onclick={() =>
        change(
          { hands: value.hands.map(() => ''), deck: '', field: '', jokers: '' },
          '札をすべて外しました。',
        )}
    >
      札をすべて外す
    </button>
  </div>
</section>

<style>
  .palette {
    background: var(--surface);
    padding: 12px 16px;
    border-radius: var(--large-radius);
  }
  .rank-list,
  .cards {
    gap: 4px;
  }
  .rank-list button {
    padding: 0;
  }
  .zone {
    display: grid;
    gap: 8px;
  }
  .zone > .spread label {
    font-weight: 700;
  }
  .cards {
    padding-top: 8px;
    max-height: 224px;
    overflow-y: auto;
  }
  .cards button {
    position: relative;
  }
  .order {
    position: absolute;
    right: 0;
    bottom: 4px;
    padding: 0 4px;
    font-size: var(--xs);
    background: var(--accent-fill);
    color: var(--on-accent);
    border-radius: var(--radius);
  }
  .tools {
    background: var(--surface);
    padding: 12px;
    gap: 12px;
    border-radius: var(--large-radius);
  }
  .tools button:not(.link) {
    padding: 8px 12px;
  }
  .move {
    align-items: end;
  }
  .move label {
    flex: 1;
    min-width: 88px;
  }
  .zone.active .cards {
    padding-bottom: 4px;
  }
</style>
