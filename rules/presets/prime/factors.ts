// 右から計算する。2^(4d) > 10^d なので、途中でも上限を超えたら打ち切れる。
function exponent(levels: Card[][], limit: i32): i32 {
  const max = limit.toString()
  let power = 1
  for (let i = levels.length - 1; i >= 0; i--) {
    const digits = Digits(levels[i])
    if (digits.length > max.length || (digits.length == max.length && digits > max)) return 0
    const n = I32.parseInt(digits)
    if (n < 2) return 0
    let value = 1
    for (let j = 0; j < power; j++) {
      if (value > limit / n) return 0
      value *= n
    }
    power = value
  }
  return power
}

// 左辺を底で繰り返し割る。巨大な指数でも左辺を超える累乗を生成しない。
function CheckExpression(): bool {
  let remaining = BigInt.fromString(Digits(action.cards))
  if (isPrime(remaining)) return false
  const rows = action.groups("factors")
  for (let i = 0; i < rows.length; i++) {
    const base = BigInt.fromString(Digits(rows[i].group("base")))
    if (!isPrime(base)) return false

    const times = exponent(Exponents(rows[i]), 4 * remaining.toString().length)
    if (times == 0) return false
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
    const levels = Exponents(rows[i])
    for (let j = 0; j < levels.length; j++) discardCards(levels[j])
  }
  return accept()
}
