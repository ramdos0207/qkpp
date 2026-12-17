// handSize は初期手札の枚数（整数、既定値11）。先手は卓の指定または抽選。
export function onStart(): void {
  const count = params.int("handSize")
  for (let round = 0; round < count; round++) {
    for (let i = 0; i < players.length; i++) deck[0].move(players[i])
  }
}

export function Draw(n: i32): i32 {
  let drawn = 0
  while (drawn < n) {
    if (deck.length == 0) {
      if (discard.length == 0 || params.string("refill") == "none") break
      while (discard.length > 0) discard[0].move(deck)
      if (params.string("refill") == "shuffle") deck.shuffle()
      else gameState["recycled"] = "1"
    }
    deck[0].move(currentPlayer)
    drawn++
  }
  return drawn
}

export function HasDrawn(): bool {
  return turnState["drawn"] == "1"
}

export function CanDraw(): bool {
  return !HasDrawn() && (deck.length > 0 || (discard.length > 0 && params.string("refill") != "none"))
}

export function DrawOne(): void {
  if (!CanDraw()) return reject()
  Draw(1)
  turnState["drawn"] = "1"
  continueTurn()
}

export function onView(): void {
  const open = params.bool("openHands")
  for (let i = 0; i < players.length; i++) {
    const marks = players[i].state["revealed"]
    if (!open && marks.length == 0) continue
    const hand = players[i].hand
    for (let j = 0, n = hand.length; j < n; j++) {
      if (open || marks.charAt(j) == "1") hand[j].show()
    }
  }
  // 初期山札を使い切った後は、公開済みの捨て札だけが山札に入る。
  if (gameState["recycled"] == "1") {
    for (let i = 0; i < deck.length; i++) deck[i].show()
  }
}
