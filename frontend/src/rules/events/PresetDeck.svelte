<script lang="ts">
  import { prefs } from '../../app'

  type Deck = {
    copies?: number | { playersPerCopy: number; minCardsPerPlayer?: number }
    jokers?: number
    cards?: Record<string, number>
  }
  interface Props {
    deck: Deck
    commit: () => void
  }

  let { deck = $bindable(), commit }: Props = $props()

  const ranks = Array.from('A23456789TJQK')
  const suits = Array.from('shdc')
  let face = $state('')
  const extra = $derived(Object.entries(deck.cards ?? {}).filter(([key]) => /^\d+$/.test(key)))
  const error = $derived(
    !face
      ? ''
      : !/^(0|[1-9]\d*)$/.test(face) || Number(face) > 2147483647
        ? '0から2147483647までの整数を、先頭に0を付けずに入力してください。'
        : deck.cards?.[face] != null
          ? '追加済みです。下の枚数を変更してください。'
          : '',
  )
  function addFace() {
    if (!face || error) return
    deck.cards = { ...deck.cards, [face]: 1 }
    face = ''
    commit()
  }
  function setCount(key: string, count: number) {
    if (!deck.cards) return
    if (count === 0) delete deck.cards[key]
    else deck.cards[key] = count
    commit()
  }
  const total = $derived(
    ranks.reduce(
      (n, rank) => n + suits.reduce((sum, suit) => sum + (deck.cards?.[rank + suit] ?? 1), 0),
      extra.reduce((sum, [, count]) => sum + count, deck.jokers ?? 2),
    ),
  )
</script>

<section class="stack">
  <div class="row">
    <h2>デッキ</h2>
    <span class="tag number">1組 {total}枚</span>
  </div>
  <div class="options">
    <label class="field">
      組数<select
        value={typeof deck.copies === 'object' ? 'auto' : 'fixed'}
        onchange={(e) => {
          deck.copies = e.currentTarget.value === 'auto' ? { playersPerCopy: 4 } : 1
          commit()
        }}
      >
        <option value="auto">人数に合わせる</option><option value="fixed">固定</option>
      </select>
    </label>
    {#if typeof deck.copies === 'object'}
      <label class="field">
        1組あたりの人数<input
          type="number"
          min="1"
          max="16"
          value={deck.copies.playersPerCopy}
          onchange={(e) => {
            if (typeof deck.copies === 'object') deck.copies.playersPerCopy = +e.currentTarget.value
            commit()
          }}
        />
      </label>
      <label class="field">
        1人あたりの最低枚数<input
          type="number"
          min="0"
          max="864"
          placeholder="指定なし"
          value={deck.copies.minCardsPerPlayer ?? ''}
          onchange={(e) => {
            if (typeof deck.copies !== 'object') return
            if (!e.currentTarget.value) delete deck.copies.minCardsPerPlayer
            else deck.copies.minCardsPerPlayer = +e.currentTarget.value
            commit()
          }}
        />
      </label>
    {:else}
      <label class="field">
        デッキ数<input
          type="number"
          min="1"
          max="16"
          value={deck.copies ?? 1}
          onchange={(e) => {
            deck.copies = +e.currentTarget.value
            commit()
          }}
        />
      </label>
    {/if}
    <label class="field">
      1組のジョーカー<input
        type="number"
        min="0"
        max="54"
        value={deck.jokers ?? 2}
        onchange={(e) => {
          deck.jokers = +e.currentTarget.value
          commit()
        }}
      />
    </label>
  </div>
  <div class="stack">
    <h3>スートなしの数字札</h3>
    <div class="row">
      <label class="field">
        札に書く数
        <input
          inputmode="numeric"
          placeholder="593"
          bind:value={face}
          onkeydown={(e) => {
            if (e.key === 'Enter' && !e.isComposing) {
              e.preventDefault()
              addFace()
            }
          }}
        />
      </label>
      <button disabled={!face || !!error} onclick={addFace}>数字札を追加</button>
    </div>
    {#if error}<small role="alert">{error}</small>{/if}
    {#each extra as [key, count] (key)}
      <div class="row">
        <label class="field num">
          {key}の枚数
          <input
            type="number"
            min="1"
            max="16"
            value={count}
            onchange={(e) => {
              const input = e.currentTarget
              if (input.value && input.reportValidity()) setCount(key, input.valueAsNumber)
              else input.value = String(count)
            }}
          />
        </label>
        <button aria-label={key + 'の札を削除'} onclick={() => setCount(key, 0)}>削除</button>
      </div>
    {/each}
  </div>
  <div>
    <h3>札ごとの枚数</h3>
    <div class="ranks">
      <div class="suits">
        <span></span>
        {#each Array.from('♠♥♦♣') as suit, i}
          <b
            class:red={i === 1 || (i === 2 && !$prefs.fourColor)}
            class:blue={i === 2 && $prefs.fourColor}
            class:green={i === 3 && $prefs.fourColor}
          >
            {suit}
          </b>
        {/each}
      </div>
      {#each ranks as rank, i}
        <b class="num">{$prefs.notation === 'numbers' ? i + 1 : rank}</b>
        {#each suits as suit}
          <input
            class="num"
            class:adjusted={(deck.cards?.[rank + suit] ?? 1) !== 1}
            inputmode="numeric"
            aria-label={rank + suit + 'の枚数'}
            type="number"
            min="0"
            max="16"
            value={deck.cards?.[rank + suit] ?? 1}
            onchange={(e) => {
              deck.cards ??= {}
              deck.cards[rank + suit] = +e.currentTarget.value
              commit()
            }}
          />
        {/each}
      {/each}
    </div>
  </div>
</section>

<style>
  .row:has(input) {
    align-items: end;
  }
  .row input {
    width: 10rem;
    max-width: 100%;
  }
  .options {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(10rem, 100%), 1fr));
    gap: 12px 16px;
    align-items: end;
  }
  h3 {
    font-size: var(--sm);
  }
  .ranks {
    display: grid;
    grid-template-columns: 1.5rem repeat(4, minmax(0, 1fr));
    align-items: center;
    gap: 4px;
    max-width: 32rem;
    margin-top: 4px;
    text-align: center;
  }
  .ranks input {
    padding-inline: 4px;
    text-align: center;
    appearance: textfield;
    scroll-margin-top: calc(2rem + 8px);
  }
  .adjusted {
    color: var(--accent);
    background: var(--subtle);
    font-weight: 700;
  }
  .ranks input::-webkit-inner-spin-button {
    appearance: none;
  }
  .suits {
    display: grid;
    grid-column: 1 / -1;
    grid-template-columns: subgrid;
    position: sticky;
    top: 0;
    background: var(--bg);
    padding-block: 4px;
  }
  .suits b {
    color: var(--suit, var(--text));
  }
  :global([data-theme='dark']) .suits b {
    color: color-mix(in srgb, var(--suit, var(--text)) 60%, var(--text));
  }
  .red {
    --suit: var(--red);
  }
  .blue {
    --suit: var(--blue);
  }
  .green {
    --suit: var(--green);
  }
</style>
