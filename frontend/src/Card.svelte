<script lang="ts">
  import { prefs } from './app'
  export let card: string
  export let size = 52
  export let selected = false
  const suits: Record<string, string> = { s: '♠', h: '♥', d: '♦', c: '♣' }
  const labels: Record<string, string> = { s: 'スペード', h: 'ハート', d: 'ダイヤ', c: 'クラブ' }
  const digits: Record<string, string> = { A: '1', T: '10', J: '11', Q: '12', K: '13' }
  $: suit = card[1] || ''
  $: rank = card[0] || '?'
  $: value = ($prefs.notation === 'numbers' && digits[rank]) || rank
  $: color =
    suit === 'd' && $prefs.fourColor
      ? 'blue'
      : suit === 'c' && $prefs.fourColor
        ? 'green'
        : suit === 'd' || suit === 'h'
          ? 'red'
          : 'black'
</script>

<span
  class="card"
  class:selected
  class:back={rank === '?'}
  role="img"
  aria-label={rank === '?' ? '伏せ札' : rank === 'X' ? 'ジョーカー' : (labels[suit] || '') + value}
  style:--width={size + 'px'}
  style:--ink={'var(--' + color + ')'}
>
  {#if rank !== '?'}
    <span class="suit">{suits[suit] || ''}</span><span>{value}</span>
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
    border: 2px solid #b6bfba;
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
  .back {
    background: var(--accent-fill);
    border-color: white;
    outline: 2px solid var(--accent-fill);
    outline-offset: -1px;
  }
</style>
