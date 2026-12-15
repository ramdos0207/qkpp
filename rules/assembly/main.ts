// Numeric, deterministic ABI. Input slots are documented in rules/README.md.
// This module never reads another player's hand or the order of the draw pile.
@external("qk", "get") declare function get(slot: i32, index: i32): i32
@external("qk", "param") declare function param(key: i32): i32

const OK = 1, FOUL = 2, COUNT = 128, ORDER = 129, GROUP = 130, NO_FACTOR = 131
const CLEAR = 256, REVOLUTION = 512
function fact(slot: i32): i32 { return get(slot, 0) }

// Ranks 3,4,...,K,A,2, Joker. Staircases cannot wrap.
function strength(rank: i32): i32 {
  return rank == 14 ? 13 : (rank + 10) % 13
}

// Evaluate shape and suit before comparing group strengths.
// Packs the strength in low bits, staircase marker in bit 4, 8-cut in bit 5.
function shape(count: i32): i32 {
  let low = 13, high = 0, deckSuit = 0, seen = 0, repeated = false
  let isStair = count >= 3, joker = 0
  for (let i = 0; i < count; ++i) {
    const r = get(1, i), suit = get(2, i), v = strength(r)
    if (r == 14) { ++joker; continue }
    low = min(low, v)
    high = max(high, v)
    repeated = repeated || (seen & (1 << v)) != 0
    seen |= 1 << v
    if (deckSuit == 0) deckSuit = suit
    if (deckSuit == 0 || deckSuit != suit) isStair = false
  }
  if (joker == count || low == high) return low | (low == 5 ? 32 : 0)
  if (!isStair || repeated || high-low >= count || count > 13) return -1
  // Assign the wildcard to the strongest legal end, unless revolution is active.
  let start = fact(5) > 0 ? max(0, high-count+1) : min(low, 13-count)
  return start | 16 | (start <= 5 && start+count > 5 ? 32 : 0)
}

function classic(count: i32, prev: i32): i32 {
  const s = shape(count)
  if (s < 0) return GROUP
  const stair = (s & 16) != 0
  if (prev > 0) {
    if (stair != (fact(23) != 0)) return GROUP
    const before = fact(22), now = s & 15
    if (before == 13 && count == 1 && get(1,0) == 3 && get(2,0) == 1) {
      return OK | CLEAR // 3 of spades
    }
    if (before == 13 || (now != 13 && (fact(5) > 0 ? now >= before : now <= before))) return ORDER
  }
  const flip = stair ? count >= 5 : count >= 4
  return OK | (flip ? REVOLUTION : 0) | ((s & 32) != 0 ? CLEAR : 0) | ((s & 31) << 16)
}

export function rule(): i32 {
  const count = fact(0), prev = fact(3)
  if (prev != 0 && count != prev) return COUNT
  if (fact(11) && !param(1)) return NO_FACTOR
  if (param(0)) return classic(count, prev)
  if (fact(12)) return OK | CLEAR // A lone joker cuts immediately, even on the lead.
  if (prev && (fact(13) || (fact(5) > 0 ? fact(4) >= 0 : fact(4) <= 0))) return ORDER
  if (fact(11)) return fact(14) ? OK : FOUL
  if (param(2) && fact(8) == 57) return OK | CLEAR
  if (param(3) && fact(8) == 1729) return OK | REVOLUTION
  return (fact(9) & param(4)) != 0 ? OK : FOUL
}

// Decisions independent of the physical card store. All arguments are
// scalar counts/flags or seats. See engine/src/rules.rs for the host ABI.
function arg(index:i32):i32 { return get(28,index) }
function groups(n:i32,k:i32):i32 { return n / k + (n % k > 0 ? 1 : 0) }

export function policy():i32 {
  const classic = param(0)
  switch (fact(27)) {
    case 0: // How many complete decks? Adjust an undersized custom deck.
      return param(6) ? param(6) : max(groups(arg(0),4),groups(arg(2),arg(1)))
    case 1: // Zero means deal every card.
      return classic ? 0 : param(5)
    case 2: // Initial seat. A missing diamond 3 falls back to the room choice.
      return classic && arg(1)>=0 ? arg(1) : arg(0)
    case 3: // Exchange strongest and weakest between corresponding places.
      return classic && arg(0)<arg(1)/2 ? max(0,2-arg(0)) : 0
    case 4: // Draw availability.
      return classic || arg(0) || arg(1) || !arg(2) ? 0 : 1
    case 5: // Penalty: count every card used in the equation.
      return param(8)<0 ? arg(0) : param(8)
    case 6: // No refill, FIFO, or shuffle.
      return classic ? 0 : param(7)
    case 7: // Clear the table after a special effect or a full lap.
      return ((arg(0)&(CLEAR|4096))!=0 || arg(1)) ? 1 : 0
    case 8: // Direction, skip and re-entry after a previous pass.
      return (param(9) ? 1 : 0) | ((arg(0)&1024) ? 2 : 0) | ((arg(0)&2048) ? 4 : 0)
    case 9: // Finished, explicitly open, or private hands.
      return arg(0) ? 2 : (param(11) ? 1 : 0)
    case 10: // Standard or team ending.
      if (arg(3) && (arg(1) || arg(4) || (arg(2)&8192))) return 2
      return arg(0)<=1 || (arg(1) && param(10)) || (arg(2)&8192) ? 1 : 0
    case 11: // Additional single-card operations (bits 5 and 6 in setup).
      return arg(0)>1 && !arg(1) ? arg(2)&96 : 0
    case 12: // Joker count: an explicit X entry overrides the default.
      return arg(0) ? arg(0) : param(12)
    case 13: // Ranking for the rematch exchange.
      return strength(arg(0))
  }
  return 0
}
