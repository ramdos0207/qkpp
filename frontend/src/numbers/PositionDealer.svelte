<script lang="ts">
  import { onDestroy, untrack } from 'svelte'
  import { hasRule, validateDraft, type Review } from '../rules/types'
  import { PositionLab } from './position-lab'
  import { parse, zoneName, type Content, type Placement } from './position'
  import { remainingDeck } from './position-pack'

  interface Props {
    value: Content
    dealing: boolean
    place: (next: Partial<Placement>, notice: string) => void
  }

  let { value, dealing = $bindable(), place }: Props = $props()

  let seed = $state(57)
  let lastCount = $state(untrack(() => value.hands.length))
  let people = $state(untrack(() => Math.min(16, lastCount)))
  let first: number | null = $state(null)
  let error = $state('')
  let active: PositionLab | undefined
  $effect(() => {
    if (lastCount !== value.hands.length) {
      lastCount = value.hands.length
      people = Math.min(16, lastCount)
    }
  })
  const diamond = $derived(hasRule(value.settings, 'diamondStart'))
  $effect(() => {
    if (first !== null && first >= people) first = null
  })
  onDestroy(() => active?.close())

  async function deal(append = false) {
    if (dealing) return
    dealing = true
    error = ''
    active = new PositionLab()
    try {
      if (!Number.isInteger(seed) || seed < 0 || seed > 4294967295)
        throw new Error('配札番号は0〜4294967295の整数を指定してください。')
      const problem = validateDraft(value.settings)
      if (problem) throw new Error(problem)
      const players = append || value.noCpuTurn ? value.hands.length : people
      await active.ask('start', {
        settings: value.settings,
        players,
        first: append ? null : value.noCpuTurn ? 0 : first,
        seed,
      })
      const { view, deck } = await active.ask<Review>('analyze')
      if (append) {
        const rest = remainingDeck(value, [...deck, ...view.hands.flat()])
        if (!rest.length)
          throw new Error('配置済みの札でデッキを使い切っています。手札か山札を減らしてください。')
        const next = [...parse(value.deck), ...rest]
        if (next.length > 1024)
          throw new Error('山札の上限は1024枚です。デッキの組数を減らしてください。')
        place({ deck: next.join(' ') }, '山札の末尾に残り' + rest.length + '枚を追加しました。')
      } else {
        if (view.hands.some((h) => h.length > 128) || deck.length > 1024)
          throw new Error(
            '1席128枚、山札1024枚の上限を超えました。デッキの設定を見直してください。',
          )
        const turn = value.noCpuTurn ? 0 : view.turn
        place(
          {
            hands: value.noCpuTurn
              ? [view.hands[0].join(' '), '']
              : view.hands.map((h) => h.join(' ')),
            deck: deck.join(' '),
            field: '',
            jokers: '',
            turn,
            seat: turn ? 0 : 1,
            own: value.own < players ? value.own : 0,
            revolution: view.revolution,
          },
          '配札番号' + seed + 'で配りました。' + zoneName(turn) + 'の手番です。',
        )
      }
    } catch (e) {
      error = (e as Error).message
    } finally {
      active.close()
      active = undefined
      dealing = false
    }
  }
</script>

<details>
  <summary>ルールに沿って配る</summary>
  <div class="stack">
    {#if value.noCpuTurn}
      <p>2人分を配り、自分の手札と山札だけを使います。</p>
    {:else}
      <p>ルール作成の試し対局と同じ配札番号を使えます。先手はルールの指定が優先されます。</p>
      <div class="form-grid">
        <label class="field">
          人数
          <select bind:value={people}>
            {#each Array(15) as _, i}
              <option value={i + 2}>{i + 2}人</option>
            {/each}
          </select>
        </label>
        <label class="field">
          {diamond ? 'ダイヤの3がないときの先手' : '先手'}
          <select bind:value={first}>
            <option value={null}>自動</option>
            {#each Array(people) as _, i}<option value={i}>{zoneName(i)}</option>{/each}
          </select>
        </label>
      </div>
    {/if}
    <div class="row">
      <label class="field">
        配札番号
        <input type="number" inputmode="numeric" min="0" max="4294967295" bind:value={seed} />
      </label>
      <button onclick={() => (seed = crypto.getRandomValues(new Uint32Array(1))[0])}>
        番号を変える
      </button>
    </div>
    <div>
      <button onclick={() => deal()}>配置を入れ替えて配る</button>
    </div>
    {#if !hasRule(value.settings, 'dealAll') || hasRule(value.settings, 'draw')}
      <div>
        <button onclick={() => deal(true)}>残りの札だけ山札に足す</button>
      </div>
      <small class="muted">
        山札の末尾に追加します。スート未指定の札は同じ数字の札に対応させます。
      </small>
    {/if}
    {#if dealing}<small role="status">配札を計算しています…</small>{/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
  </div>
</details>

<style>
  .stack {
    padding-top: 12px;
    gap: 12px;
  }
  .row {
    align-items: end;
  }
  .row .field {
    flex: 1;
    min-width: 144px;
  }
</style>
