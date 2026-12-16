// 左辺を底で繰り返し割る。巨大な指数でも左辺を超える累乗を生成しない。
function CheckExpression(): bool {
  let remaining = BigInt.fromString(Digits(action.cards))
  if (isPrime(remaining)) return false
  const rows = action.groups("factors")
  for (let i = 0; i < rows.length; i++) {
    const base = BigInt.fromString(Digits(rows[i].group("base")))
    if (!isPrime(base)) return false

    const exponent = rows[i].group("exponent")
    let times = 1
    if (exponent.length > 0) {
      // 2^(4d) > 10^d。指数を i32 に変換する前に桁数で上限を調べる。
      const digits = Digits(exponent)
      const limit = (4 * remaining.toString().length).toString()
      if (digits.length > limit.length || (digits.length == limit.length && digits > limit)) return false
      times = I32.parseInt(digits)
      if (times < 2) return false
    }
    for (let j = 0; j < times; j++) {
      if ((remaining % base).toString() != "0") return false
      remaining = remaining / base
    }
  }
  return remaining.toString() == "1"
}

function discardCards(cards: Card[]): void {
  for (let i = 0; i < cards.length; i++) cards[i].move(discard)
}

export function onPlay(): void {
  const rows = action.groups("factors")
  if (rows.length == 0) return
  if (!CheckExpression()) {
    Penalty()
    Pass()
    return accept("foul")
  }
  PutCards()
  for (let i = 0; i < rows.length; i++) {
    discardCards(rows[i].group("base"))
    discardCards(rows[i].group("exponent"))
  }
  return accept()
}
