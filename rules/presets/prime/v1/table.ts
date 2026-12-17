export function HasField(): bool {
  return field.length > 0
}

export function PutCards(): void {
  const cards = action.cards
  fieldState["number"] = Digits(cards)
  for (let i = 0; i < cards.length; i++) cards[i].move(field)
}

export function ClearField(): void {
  while (field.length > 0) field[0][0].move(discard)
}

export function Cut(): void {
  PutCards()
  ClearField()
  nextTurn(currentPlayer)
}

// パスは最後の出し札に記録する。新しい手が積まれたら全員が再び出せる。
export function Pass(): void {
  if (HasField()) {
    field[field.length - 1].state["pass:" + currentPlayer.seat.toString()] = "1"
  }
  nextTurn()
}

export function onTimeup(): void {
  Pass()
}

export function onResolve(): void {
  if (!HasField()) return
  const top = field[field.length - 1]
  const owner = top.player
  if (owner == null) return
  for (let i = 0; i < players.length; i++) {
    if (!players[i].active || i == owner.seat) continue
    if (top.state["pass:" + i.toString()] != "1") return
  }
  const seat = owner.seat
  ClearField()
  // 上がり・退出で最後の出し手が抜けていたら、その次の参加者から。
  for (let i = 0; i < players.length; i++) {
    const p = players[(seat + i) % players.length]
    if (p.active) {
      nextTurn(p)
      return
    }
  }
}
