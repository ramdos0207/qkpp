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
  if (fact(12)) return OK | (fact(13) ? CLEAR : 0) // single X
  if (prev && (fact(13) || (fact(5) > 0 ? fact(4) >= 0 : fact(4) <= 0))) return ORDER
  if (fact(11)) return fact(14) ? OK : FOUL
  if (param(2) && fact(8) == 57) return OK | CLEAR
  if (param(3) && fact(8) == 1729) return OK | REVOLUTION
  return (fact(9) & param(4)) != 0 ? OK : FOUL
}
