<script lang="ts">
  import { prefs } from './app'
  interface Props {
    card: string
    size?: number
    selected?: boolean
    joker?: number | null
  }

  let { card, size = 52, selected = false, joker = null }: Props = $props()
  const suits: Record<string, string> = { s: '♠', h: '♥', d: '♦', c: '♣' }
  const labels: Record<string, string> = { s: 'スペード', h: 'ハート', d: 'ダイヤ', c: 'クラブ' }
  const digits: Record<string, string> = { A: '1', T: '10', J: '11', Q: '12', K: '13' }
  const numeric = $derived(/^\d+$/.test(card))
  const suit = $derived(numeric ? '' : card[1] || '')
  const rank = $derived(numeric ? card : card[0] || '?')
  const declared = $derived(rank === 'X' && joker != null ? '0A23456789TJQK'[joker] : undefined)
  const face = $derived(declared ?? rank)
  const value = $derived(($prefs.notation === 'numbers' && digits[face]) || face)
  const color = $derived(
    suit === 'd' && $prefs.fourColor
      ? 'blue'
      : suit === 'c' && $prefs.fourColor
        ? 'green'
        : suit === 'd' || suit === 'h'
          ? 'red'
          : 'black',
  )
</script>

<span
  class="card"
  class:selected
  class:declared
  class:back={rank === '?'}
  role="img"
  aria-label={declared
    ? 'ジョーカーを' + joker + 'として宣言'
    : rank === '?'
      ? '伏せ札'
      : rank === 'X'
        ? 'ジョーカー'
        : (labels[suit] || '') + value}
  style:font-size={numeric && value.length > 2
    ? ((size - 6) * 1.55) / value.length + 'px'
    : undefined}
  style:--width={size + 'px'}
  style:--ink={'var(--' + color + ')'}
>
  {#if rank !== '?'}
    <span class="suit">{suits[suit] || ''}</span><span>{value}</span>
    {#if declared}<span class="assignment">X→{joker}</span>{/if}
  {/if}
</span>

<style>
  .card {
    display: inline-grid;
    place-items: center;
    position: relative;
    flex: none;
    vertical-align: middle;
    width: var(--width);
    aspect-ratio: 63/88;
    font-size: min(2rem, calc(var(--width) * 0.56));
    font-weight: 700;
    line-height: 1;
    letter-spacing: 0;
    background: white;
    color: var(--ink);
    user-select: none;
    border: 2px solid var(--card-border);
    border-radius: max(5px, calc(var(--width) * 0.11));
    font-variant-numeric: tabular-nums;
  }
  .suit {
    position: absolute;
    top: 5%;
    left: 9%;
    font-family: Arial, sans-serif;
    font-size: calc(var(--width) * 0.29);
  }
  .selected {
    border-color: var(--accent);
    transform: translateY(-8px);
  }
  .declared {
    padding-bottom: calc(var(--width) * 0.35);
    overflow: hidden;
    border-color: var(--black);
  }
  .assignment {
    position: absolute;
    inset: auto 0 0;
    background: var(--black);
    color: white;
    font-size: min(var(--sm), calc(var(--width) * 0.3));
    line-height: 1.4;
    white-space: nowrap;
  }
  .back {
    background: var(--accent-fill);
    border-color: white;
    outline: 2px solid var(--accent-fill);
    outline-offset: -1px;
  }
</style>
