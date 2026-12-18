function symbols(cards: Card[]): string {
  let text = ""
  for (let i = 0; i < cards.length; i++) text += cards[i].symbol
  return text
}

// 捨て札から山札への補充や、場流しの移動は含めない。
function drawn(): string {
  const record = history[history.length - 1]
  let text = ""
  const moves = record.moves
  for (let i = 0; i < moves.length; i++) {
    const move = moves[i]
    if (move.to == record.player) text += move.card.symbol
  }
  return text
}

export function DrawNotation(): string {
  return "D(" + drawn() + ")"
}

export function PassNotation(): string {
  return "%"
}

export function PlayNotation(): string {
  let text = symbols(action.cards)
  const rows = action.groups("factors")
  for (let i = 0; i < rows.length; i++) {
    text += (i == 0 ? "=" : "*") + symbols(rows[i].group("base"))
    const levels = Exponents(rows[i])
    for (let j = 0; j < levels.length; j++) text += "^" + symbols(levels[j])
  }
  if (action.tag == "foul") text += ",P(" + drawn() + ")"
  const cards = action.allCards
  for (let i = 0; i < cards.length; i++) {
    if (cards[i].declared) text += "|X=" + "0A23456789TJQK".charAt(cards[i].declaration)
  }
  if (action.tag != "disqualified" && history[history.length - 1].player.hand.length == 0) text += "#"
  return text
}
