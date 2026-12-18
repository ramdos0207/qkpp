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
  if (params.bool("openHands")) {
    for (let i = 0; i < players.length; i++) {
      const hand = players[i].hand
      for (let j = 0; j < hand.length; j++) hand[j].show()
    }
  }
  // 操作の確定時だけ、誤宣言の内容を数譜に残す。手札の表示時に処理中の操作はない。
  if (action.tag == "foul") {
    const played = action.allCards
    for (let i = 0; i < played.length; i++) played[i].show()
  }
  // 初期山札を使い切った後は、公開済みの捨て札だけが山札に入る。
  if (gameState["recycled"] == "1") {
    for (let i = 0; i < deck.length; i++) deck[i].show()
  }
}
