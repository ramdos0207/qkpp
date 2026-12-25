<script lang="ts">
  import { cached, me, remember, toast } from '../app'
  import { prepareLayout, type Layout } from './trial-position'
  import { hasRule, type Settings } from './types'
  interface Props {
    settings: Settings
    players: number
    layout: Layout
    seed: number
    busy: boolean
  }

  let { settings, players = $bindable(), layout = $bindable(), seed, busy }: Props = $props()

  type Stored = { name: string; position: Layout }
  let title = $state('')
  let error = $state('')
  let saved: Stored[] = $state([])
  let sure = $state(false)
  const key = $derived('rules.positions.' + $me.id)
  $effect(() => {
    saved = cached<Stored[]>(key, [])
  })
  const exists = $derived(saved.some((item) => item.name === title.trim()))
  $effect(() => {
    if (layout.turn >= players) layout.turn = 0
  })
  $effect(() => {
    if (layout.fieldSeat >= players || layout.fieldSeat === layout.turn)
      layout.fieldSeat = (layout.turn + 1) % players
  })
  function load(item: Stored) {
    layout = $state.snapshot(item.position)
    players = layout.hands.length
    title = item.name
    sure = false
    error = ''
  }
  function store(discard = false) {
    const name = title.trim()
    if (!name) return
    const next = cached<Stored[]>(key, []).filter((item) => item.name !== name)
    if (!discard)
      next.unshift({
        name,
        position: {
          ...layout,
          hands: Array.from({ length: players }, (_, i) => layout.hands[i] ?? ''),
        },
      })
    if (next.length > 20) {
      error = '保存できる局面は20件までです。使わない局面を削除してください。'
      return
    }
    if (!remember(key, next)) {
      error = '端末に保存できません。ブラウザの設定や保存容量を確認してください。'
      return
    }
    saved = cached<Stored[]>(key, [])
    sure = false
    error = ''
    toast(discard ? '保存した局面を削除しました。' : '試し対局の局面をこの端末に保存しました。')
  }
</script>

<fieldset disabled={busy} class="stack">
  <div class="form-grid">
    {#if saved.length}
      <label class="field">
        端末に保存した局面
        <select
          onchange={(e) => {
            load(saved[Number(e.currentTarget.value)])
            e.currentTarget.value = ''
          }}
        >
          <option value="" disabled selected>局面を選ぶ</option>
          {#each saved as item, i}<option value={i}>
              {item.name}（{item.position.hands.length}人）
            </option>{/each}
        </select>
      </label>
    {/if}
    <label class="field">
      手番
      <select bind:value={layout.turn}>
        {#each Array(players) as _, i}<option value={i}>席{i + 1}</option>{/each}
      </select>
    </label>
  </div>
  <small class="muted">
    スートはAにs・h・d・cを添えてAsのように書きます。省略時はスペードです。配札枚数やデッキの構成を無視して指定できます。
  </small>
  <div class="form-grid">
    {#each Array(players) as _, i}
      <label class="field">
        席{i + 1}の手札
        <textarea
          class="number"
          rows="2"
          maxlength="512"
          spellcheck="false"
          required
          placeholder="QK5s7d"
          bind:value={layout.hands[i]}></textarea>
      </label>
    {/each}
    <label class="field">
      山札（左が先）
      <textarea
        class="number"
        rows="2"
        maxlength="3072"
        spellcheck="false"
        placeholder="山札なし"
        bind:value={layout.deck}></textarea>
    </label>
  </div>
  <div class="form-grid">
    <label class="field">
      場の札<input class="number" maxlength="256" placeholder="空の場" bind:value={layout.field} />
    </label>
    {#if layout.field}
      <label class="field">
        場の札を出した席
        <select bind:value={layout.fieldSeat}>
          {#each Array(players) as _, i}
            {#if i !== layout.turn}<option value={i}>席{i + 1}</option>{/if}
          {/each}
        </select>
      </label>
    {/if}
    <label class="field">
      最初に試す手（任意）
      <input class="number" maxlength="256" placeholder="6=2*3" bind:value={layout.proposal} />
    </label>
  </div>
  <div class="row">
    <label class="check"><input type="checkbox" bind:checked={layout.revolution} />革命中</label>
    {#if hasRule(settings, 'draw')}
      <label class="check"><input type="checkbox" bind:checked={layout.drew} />ドロー済み</label>
    {/if}
    <button type="button" onclick={() => (layout = prepareLayout(settings, players, seed))}>
      札を自動で埋める
    </button>
  </div>
  {#if layout.drew}<small class="muted">
      手番の人の手札の最後の1枚を、山札から引いた手順として再現します。
    </small>{/if}
  <div class="save">
    <label class="field">
      保存名<input maxlength="40" bind:value={title} oninput={() => (sure = false)} />
    </label>
    <button type="button" disabled={!title.trim()} onclick={() => store()}>
      {exists ? '局面を更新' : '端末に保存'}
    </button>
    {#if exists}
      {#if sure}
        <button class="danger" type="button" onclick={() => store(true)}>削除を確定</button>
        <button type="button" onclick={() => (sure = false)}>キャンセル</button>
      {:else}
        <button type="button" onclick={() => (sure = true)}>削除</button>
      {/if}
    {/if}
  </div>
  {#if error}<small role="alert" class="error">{error}</small>{/if}
</fieldset>

<style>
  .save {
    display: flex;
    gap: 8px;
    align-items: flex-end;
    flex-wrap: wrap;
  }
  .save label {
    flex: 1 1 160px;
  }
</style>
