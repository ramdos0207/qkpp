// 3, 4, …, K, A, 2, X を 0〜13 で表す。
function strength(c: Card): i32 {
  return c.rank == 14 ? 13 : (c.rank + 10) % 13
}

function offer(p: Player, strong: bool, count: i32): Card[] {
  const cards = new Array<Card>()
  for (let i = 0; i < p.hand.length; i++) cards.push(p.hand[i])
  cards.sort((a: Card, b: Card): i32 => strength(a) - strength(b))
  return strong ? cards.slice(cards.length - count) : cards.slice(0, count)
}

export function onStart(): void {
  let seat = 0
  while (deck.length > 0) {
    deck[0].move(players[seat])
    seat = (seat + 1) % players.length
  }
  if (games.length > 0) {
    const prev = games[games.length - 1].players
    const order = new Array<Player>(players.length)
    for (let i = 0; i < players.length; i++) order[prev[i].place - 1] = players[i]
    for (let i = 0; i < 2 && i < players.length / 2; i++) {
      const a = order[i], b = order[players.length - i - 1]
      const n = min(2 - i, min(a.hand.length, b.hand.length))
      const low = offer(a, false, n), high = offer(b, true, n)
      for (let j = 0; j < n; j++) {
        low[j].move(b)
        high[j].move(a)
      }
    }
  }
  for (let i = 0; i < players.length; i++) {
    const hand = players[i].hand
    for (let j = 0; j < hand.length; j++) {
      if (hand[j].rank == 3 && hand[j].suit == 3) return nextTurn(players[i])
    }
  }
}

export function Revolution(): bool { return gameState["revolution"] == "1" }

function clear(): void {
  while (field.length > 0) field[0][0].move(discard)
}

export function onPlay(): void {
  const cards = action.cards, n = cards.length
  let low = 13, high = -1, suit = 0, mask = 0, suited = true
  for (let i = 0; i < n; i++) {
    const c = cards[i], v = strength(c)
    if (v == 13) continue
    if (c.suit == 0 || (suit != 0 && suit != c.suit) || (mask & (1 << v)) != 0) suited = false
    suit = c.suit
    mask |= 1 << v
    low = min(low, v)
    high = max(high, v)
  }
  const stair = high > low
  if (stair) {
    if (!suited || n < 3 || n > 13 || high - low >= n) return reject("同じ数字の組か同じマークの階段を出してください。")
    low = Revolution() ? max(0, high - n + 1) : min(low, 13 - n)
  }
  let cut = low <= 5 && low + (stair ? n : 1) > 5
  if (field.length > 0) {
    const top = field[field.length - 1]
    if (n != top.length || stair != (top.state["stair"] == "1")) return reject("場と同じ種類・枚数で出してください。")
    const before = I32.parseInt(top.state["strength"])
    if (before == 13 && n == 1 && cards[0].rank == 3 && cards[0].suit == 1) cut = true
    else if (before == 13 || (low != 13 && (Revolution() ? low >= before : low <= before))) return reject("場より強い札を出してください。")
  }
  for (let i = 0; i < n; i++) cards[i].move(field)
  const play = field[field.length - 1]
  play.state["strength"] = low.toString()
  play.state["stair"] = stair ? "1" : ""
  if (n >= (stair ? 5 : 4)) gameState["revolution"] = Revolution() ? "" : "1"
  if (cut) {
    clear()
    nextTurn(currentPlayer)
  }
  return accept(low.toString() + (stair ? "s" : ""))
}

export function Pass(): void {
  if (field.length > 0) fieldState["pass:" + currentPlayer.seat.toString()] = "1"
  nextTurn()
}
export function onTimeup(): void { Pass() }

export function onResolve(): void {
  if (field.length == 0) return
  const owner = field[field.length - 1].player!
  // パスした席は場が流れるまで飛ばす。手番外の退出でも全員パスを調べる。
  for (let k = 1; k <= players.length; k++) {
    const p = players[(currentPlayer.seat + k) % players.length]
    if (p.active && p.seat != owner.seat && fieldState["pass:" + p.seat.toString()] == "") {
      if (action.id != "$leave" || !currentPlayer.active) nextTurn(p)
      return
    }
  }
  clear()
  nextTurn(owner)
}

export function onView(): void {
  if (!params.bool("openHands")) return
  for (let i = 0; i < players.length; i++) {
    const hand = players[i].hand
    for (let j = 0; j < hand.length; j++) hand[j].show()
  }
}
