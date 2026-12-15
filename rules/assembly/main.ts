// Immutable dispatcher for named QK++ rules. Each named function below is
// also extracted verbatim for the browser's "copy and edit" action. Shared
// helpers read only public data. No player-authored source is linked here.
@external("qk", "get") declare function get(slot: i32, index: i32): i32
@external("qk", "param") declare function param(key: i32): i32

const OK = 1, FOUL = 2, COUNT = 128, ORDER = 129, GROUP = 130, NO_FACTOR = 131
const CLEAR = 256, REVOLUTION = 512
function fact(slot: i32): i32 { return get(slot, 0) }
function arg(index: i32): i32 { return get(28, index) }

// The bit numbers match engine/src/system.rs. An explicit empty selection
// carries a sentinel at bit 24. Older standalone ABI callers set no mask.
function active(bit: i32, legacy: bool): bool {
  return param(13) != 0 ? (param(13) & (1 << bit)) != 0 : legacy
}

function selected(bit: i32, legacy: bool): bool {
  return param(13) != 0 ? (param(14) & (1 << bit)) != 0 : legacy
}

// Placement and progress parts. The host checks every index, count and
// capability before making any change to its own physical card store.
function dealAll(): i32 {
  return 0
}

function diamondStart(): i32 {
  return arg(1) >= 0 ? arg(1) : arg(0)
}

function exchange(): i32 {
  return arg(0) < arg(1) / 2 ? max(0, 2 - arg(0)) : 0
}

function draw(): i32 {
  return arg(0) || arg(1) || !arg(2) ? 0 : 1
}

function refill(): i32 {
  return param(7)
}

function passLock(): i32 {
  return 1
}

function penalty(): i32 {
  return param(8) < 0 ? arg(0) : param(8)
}

function firstWin(): i32 {
  return arg(0) && arg(1) >= max(1, param(15)) ? 1 : 0
}

// Seat references here start at one. Zero denotes no eligible recipient.
function give(): i32 {
  return arg(param(16))
}

function discard(): i32 {
  return arg(0) >= max(2, param(17)) ? 1 : 0
}

// Hand parts return a verdict and/or effects. Zero keeps the earlier
// decision. Rank groups also write their strength and staircase marker.
function sameCount(): i32 {
  return fact(3) != 0 && fact(0) != fact(3) ? COUNT : 0
}

function jokerCut(): i32 {
  return fact(12) ? OK | CLEAR : 0
}

function numberOrder(prior: i32): i32 {
  if (fact(3) == 0) return 0
  if (fact(13)) return fact(12) && (prior & CLEAR) ? 0 : ORDER
  if (fact(12)) return 0
  return (fact(5) ? fact(4) >= 0 : fact(4) <= 0) ? ORDER : 0
}

function numberKind(): i32 {
  if (fact(12) || fact(11)) return 0
  return (fact(9) & param(4)) != 0 ? OK : FOUL
}

function factors(): i32 {
  if (!fact(11)) return 0
  return fact(14) ? OK : FOUL
}

function cut57(): i32 {
  return !fact(11) && fact(8) == 57 ? OK | CLEAR : 0
}

function revolution1729(): i32 {
  return !fact(11) && fact(8) == 1729 ? OK | REVOLUTION : 0
}

function strength(rank: i32): i32 {
  return rank == 14 ? 13 : (rank + 10) % 13
}

function exchangeOrder(): i32 {
  const r = arg(0)
  switch (param(18)) {
    case 1: return strength(r)
    case 2: return r == 14 ? 14 : 14 - r
    case 3:
      if (r == 14) return 32
      return r == 2 || r == 3 || r == 5 || r == 7 || r == 11 || r == 13 ? 16 + r : r
  }
  return r
}

function classicGroups(): i32 {
  let value = 13
  for (let i = 0; i < fact(0); i++) {
    const r = strength(get(1, i))
    if (r == 13) continue
    if (value != 13 && r != value) return GROUP
    value = r
  }
  return OK | (value << 16)
}

function stairs(prior: i32): i32 {
  if ((prior & 255) != GROUP) return fact(23) ? GROUP : 0
  const count = fact(0)
  if (count < 3 || count > 13 || (fact(3) && !fact(23))) return GROUP
  let low = 13, high = 0, deckSuit = 0, seen = 0
  for (let i = 0; i < count; ++i) {
    const r = get(1, i), suit = get(2, i), v = strength(r)
    if (r == 14) continue
    if (!deckSuit) deckSuit = suit
    if (!deckSuit || deckSuit != suit || (seen & (1 << v))) return GROUP
    low = min(low, v)
    high = max(high, v)
    seen |= 1 << v
  }
  if (high - low >= count) return GROUP
  const start = fact(5) ? max(0, high - count + 1) : min(low, 13 - count)
  return OK | ((start | 16) << 16)
}

function classicOrder(prior: i32): i32 {
  if (fact(3) == 0) return 0
  const before = fact(22), now = (prior >> 16) & 15
  if (before == 13) return ORDER
  if (now == 13) return 0
  return (fact(5) ? now >= before : now <= before) ? ORDER : 0
}

function spade3(): i32 {
  if (fact(3) != 1 || fact(0) != 1) return 0
  if (fact(22) == 13 && get(1, 0) == 3 && get(2, 0) == 1) return OK | CLEAR
  return 0
}

function cut8(prior: i32): i32 {
  const low = (prior >> 16) & 15
  const length = (prior & (1 << 20)) != 0 ? fact(0) : 1
  return low <= 5 && low + length > 5 ? CLEAR : 0
}

function classicRevolution(prior: i32): i32 {
  const stair = (prior & (1 << 20)) != 0
  return fact(0) >= (stair ? 5 : 4) ? REVOLUTION : 0
}

function combine(flags: i32, change: i32): i32 {
  if (change & 255) flags &= ~255
  return flags | change
}

function playable(flags: i32): bool { return (flags & 255) < COUNT }

// One call handles all contiguous, unreplaced parts. A replaced part splits
// the sequence; the next call resumes with the previous result in slot 25.
export function rule(): i32 {
  const classic = param(0) != 0
  let flags = fact(25)
  if (!flags) {
    flags = fact(11) && !param(1) ? NO_FACTOR : OK
  }
  if (selected(7, true)) flags = combine(flags, sameCount())
  if (playable(flags) && selected(8, !classic)) flags = combine(flags, jokerCut())
  if (!classic) {
    if (playable(flags) && selected(9, true)) flags = combine(flags, numberOrder(flags))
    if (playable(flags) && selected(10, true)) flags = combine(flags, numberKind())
    if (playable(flags) && selected(11, param(1) != 0)) flags = combine(flags, factors())
    if (playable(flags) && selected(12, param(2) != 0)) flags = combine(flags, cut57())
    if (playable(flags) && selected(13, param(3) != 0)) flags = combine(flags, revolution1729())
  } else {
    if (playable(flags) && selected(14, true)) flags = combine(flags, classicGroups())
    if ((playable(flags) || (flags & 255) == GROUP) && selected(15, true)) flags = combine(flags, stairs(flags))
    if (playable(flags) && selected(16, true)) flags = combine(flags, classicOrder(flags))
    if ((playable(flags) || (flags & 255) == ORDER) && selected(17, true)) flags = combine(flags, spade3())
    if (playable(flags) && selected(18, true)) flags = combine(flags, cut8(flags))
    if (playable(flags) && selected(19, true)) flags = combine(flags, classicRevolution(flags))
  }
  return flags
}

// Operations that must remain under host control (including privacy and
// possession) are deliberately absent from the list of replaceable parts.
function groups(n: i32, k: i32): i32 { return n / k + (n % k > 0 ? 1 : 0) }

export function policy(): i32 {
  const classic = param(0) != 0
  switch (fact(27)) {
    case 0:
      return param(6) ? param(6) : max(groups(arg(0), 4), groups(arg(2), arg(1)))
    case 1:
      return active(0, classic) ? dealAll() : param(5)
    case 2:
      return active(1, classic) ? diamondStart() : arg(0)
    case 3:
      return active(2, classic) ? exchange() : 0
    case 4:
      return active(3, !classic) ? draw() : 0
    case 5:
      return active(6, !classic) ? penalty() : 0
    case 6:
      return active(4, !classic) ? refill() : 0
    case 7:
      return ((arg(0) & (CLEAR | 4096)) != 0 || arg(1)) ? 1 : 0
    case 8:
      return (active(5, param(9) != 0) ? passLock() : 0) | ((arg(0) & 1024) ? 2 : 0) | ((arg(0) & 2048) ? 4 : 0)
    case 9:
      return arg(0) ? 2 : (param(11) ? 1 : 0)
    case 10:
      if (arg(3) && (arg(1) || arg(4) || (arg(2) & 8192))) return 2
      return arg(0) <= 1 || (!param(13) && arg(1) && param(10)) || (arg(2) & (8192 | (1 << 29))) ? 1 : 0
    case 11:
      return arg(0) > 1 && !arg(1) ? arg(2) & 96 : 0
    case 12:
      return arg(0) ? arg(0) : param(12)
    case 13:
      return strength(arg(0))
    case 14:
      return active(20, param(10) != 0) ? firstWin() : 0
    case 15:
      return active(21, false) ? give() : 0
    case 16:
      return active(22, false) ? discard() : 0
    case 17:
      return active(23, false) ? exchangeOrder() : strength(arg(0))
  }
  return 0
}
