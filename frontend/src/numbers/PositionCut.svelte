<script lang="ts">
  import { untrack } from 'svelte'
  import Card from '../Card.svelte'
  import { hasRule, isClassic, modified, preset, presets, type Preset } from '../rules/types'
  import { cardsOnly } from '../play/mode'
  import { parse, position, zoneName, type Content } from './position'

  interface Props {
    value: Content
    accept: (next: Content) => void
  }

  let { value, accept }: Props = $props()

  let opponent = $state(
    untrack(() => (value.field ? value.seat : (value.turn + 1) % value.hands.length)),
  )
  let official: Preset = $state(
    untrack(() =>
      isClassic(value.settings)
        ? 'classic'
        : value.settings.preset === 'classic'
          ? 'standard'
          : value.settings.preset,
    ),
  )
  let expanded = $state(false)
  let retain = $state(true)
  let draws = $state<number>()
  let omitted: string[] = $state([])
  let error = $state('')
  const seats = $derived(value.noCpuTurn ? [value.turn] : [value.turn, opponent])
  const hands = $derived(seats.map((i) => parse(value.hands[i])))
  const field = $derived(parse(value.field))
  const deck = $derived(parse(value.deck))
  const target = $derived(preset(official))
  const loneX = $derived(hasRule(target, 'jokerCut') && field.length === 1 && field[0] === 'X')
  const unassigned = $derived(
    field.length > 1 && field.includes('X') && !cardsOnly(target) && cardsOnly(value.settings),
  )
  const includeField = $derived(
    !!value.field && opponent === value.seat && !loneX && !unassigned && retain,
  )
  const kept = $derived(
    hands.map((cards, i) => cards.filter((_, j) => !omitted.includes(seats[i] + '-' + j))),
  )
  const used = $derived(kept.flat().length + (includeField ? field.length : 0))
  const limit = $derived(Math.min(deck.length, Math.max(0, 16 - used)))
  const take = $derived(Math.min(limit, draws ?? 2))
  const missing = $derived(kept.some((h) => !h.length))

  function omit(key: string) {
    omitted = omitted.includes(key) ? omitted.filter((k) => k !== key) : [...omitted, key]
    error = ''
  }
  function prepare() {
    const suffix = '　詰め'
    const next: Content = {
      ...value,
      title: value.title ? value.title.slice(0, 60 - suffix.length) + suffix : '終盤からの詰め',
      intended: '',
      hands: [kept[0].join(' '), kept[1]?.join(' ') ?? ''],
      seat: 1,
      own: 0,
      turn: 0,
      field: includeField ? value.field : '',
      jokers: includeField && !cardsOnly(target) ? value.jokers : '',
      deck: deck.slice(0, take).join(' '),
      settings: target,
    }
    try {
      position(next)
      accept(next)
    } catch (e) {
      error = (e as Error).message
    }
  }
</script>

<details class="panel" bind:open={expanded}>
  <summary>2人の詰めを切り出す</summary>
  {#if expanded}
    <div class="stack">
      {#if value.revolution || modified(value.settings)}
        <p>
          {#if value.revolution}革命を引き継ぎます。{/if}
          {#if modified(value.settings)}ルールの変更は引き継ぎません。{/if}
        </p>
      {/if}
      <label class="field">
        詰めの公式プリセット
        <select bind:value={official} onchange={() => (error = '')}>
          {#each Object.entries(presets) as [id, title]}
            <option value={id}>{title}</option>
          {/each}
        </select>
      </label>
      {#if value.hands.length > 2}
        <label class="field">
          相手にする席
          <select bind:value={opponent} onchange={() => (error = '')}>
            {#each value.hands as hand, seat}
              {#if seat !== value.turn}
                <option value={seat}>{zoneName(seat)}（{parse(hand).length}枚）</option>
              {/if}
            {/each}
          </select>
        </label>
      {/if}
      <small>残す手札</small>
      {#each hands as cards, i}
        <section>
          <b>{i === 0 ? '解く側' : '相手'}　{zoneName(seats[i])}　{kept[i].length}枚</b>
          <div class="row cards">
            {#each cards as card, j}
              {@const id = seats[i] + '-' + j}
              {@const keep = !omitted.includes(id)}
              <button class="bare" aria-pressed={keep} onclick={() => omit(id)}>
                <Card {card} size={40} selected={keep} />
              </button>
            {:else}
              <small class="error">手札を読めません。元の配置を確認してください。</small>
            {/each}
          </div>
        </section>
      {/each}
      {#if omitted.length}
        <div><button class="link" onclick={() => (omitted = [])}>手札を全部戻す</button></div>
      {/if}
      {#if value.field}
        {#if opponent !== value.seat || loneX || unassigned}
          <small class="warning">
            {loneX
              ? 'Xの1枚出しなので'
              : unassigned
                ? '元のXには数字の指定がないので'
                : '場の札を出した席が外れるので'}場を空にします。
          </small>
        {:else}
          <label class="check">
            <input type="checkbox" bind:checked={retain} onchange={() => (error = '')} />
            場の札を残す（{field.length}枚）
          </label>
        {/if}
      {/if}
      {#if deck.length}
        <label class="field">
          山札を先頭から残す枚数
          <select value={take} onchange={(e) => (draws = Number(e.currentTarget.value))}>
            {#each Array(limit + 1) as _, n}<option value={n}>{n}枚</option>{/each}
          </select>
        </label>
        {#if take}
          <div class="row cards">
            {#each deck.slice(0, take) as card}<Card {card} size={36} />{/each}
          </div>
        {/if}
        <small class="muted">山札が少ないほど検証は軽くなります。</small>
      {:else if value.deck.trim()}
        <small class="warning">山札を読めないため、山札なしで開きます。</small>
      {/if}
      <strong class="number">合計{used + take}枚 / 16枚</strong>
      {#if missing}
        <small class="error">
          {value.noCpuTurn ? '自分' : '両方'}の手札を1枚以上残してください。
        </small>
      {:else if used > 16}
        <small class="error">あと{used - 16}枚外してください。</small>
      {/if}
      {#if error}<small role="alert" class="error">{error}</small>{/if}
      <button disabled={missing || used > 16} onclick={prepare}>別の草案として開く</button>
      <small class="muted">元の下書きは更新しません。解説と検証は新しく作成します。</small>
    </div>
  {/if}
</details>

<style>
  .stack {
    gap: 12px;
    margin-top: 12px;
  }
  .cards {
    padding-top: 8px;
    gap: 4px;
    max-height: 224px;
    overflow-y: auto;
  }
  .cards button[aria-pressed='false'] {
    position: relative;
  }
  .cards button[aria-pressed='false']::after {
    content: '';
    position: absolute;
    width: 100%;
    height: 2px;
    transform: rotate(-45deg);
    background: var(--muted);
  }
</style>
