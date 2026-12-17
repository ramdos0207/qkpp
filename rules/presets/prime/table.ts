export function HasField(): bool {
  return field.length > 0
}

// 公開した札を手札内の位置で記録する。罰札と通常のドローは末尾に加わる。
// 正しく出したときは式の右辺も含めて、その位置を除いて詰め直す。
function updateRevealed(foul: bool): void {
  const before = playerState["revealed"]
  if (!foul && before.length == 0) return
  const hand = currentPlayer.hand
  const played = action.allCards
  const marks = new Array<string>()
  for (let i = 0, n = hand.length; i < n; i++) {
    const card = hand[i]
    let selected = false
    for (let j = 0; j < played.length; j++) {
      if (card.sameAs(played[j])) {
        selected = true
        break
      }
    }
    if (!selected || foul) marks.push(selected || before.charAt(i) == "1" ? "1" : "0")
  }
  playerState["revealed"] = marks.includes("1") ? marks.join("") : ""
}

export function PutCards(): void {
  updateRevealed(false)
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
  if (action.tag == "foul") updateRevealed(true)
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
