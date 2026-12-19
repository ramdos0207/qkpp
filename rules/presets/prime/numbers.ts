// 札の並びを十進表記にする。J・Q・Kはそれぞれ11・12・13。
export function Digits(cards: Card[]): string {
  const base = params.int("base")
  if (base >= 2 && base != 10) {
    let n = BigInt.fromInt(0)
    for (let i = 0; i < cards.length; i++) {
      const v = cards[i].declared ? cards[i].declaration : cards[i].rank
      let scale = i64(base)
      while (scale <= v) scale *= base
      n = n * BigInt.fromString(scale.toString()) + BigInt.fromInt(v)
    }
    return n.toString()
  }
  let text = ""
  for (let i = 0; i < cards.length; i++) {
    const card = cards[i]
    text += (card.declared ? card.declaration : card.rank).toString()
  }
  return text
}

// 末尾の省略だけを取り除き、途中の空欄は valid で拒否する。
export function Exponents(row: Action): Card[][] {
  const levels = [row.group("exponent"), row.group("exponent2"), row.group("exponent3")]
  while (levels.length > 0 && levels[levels.length - 1].length == 0) levels.pop()
  return levels
}

export function NeedsDeclaration(): bool {
  return form.cards.length > 1 || form.groups("factors").length > 0
}

export function IsSoloJoker(): bool {
  return action.cards.length == 1 && action.cards[0].symbol == "X"
    && action.groups("factors").length == 0
}

export function IsPlainNumber(n: i32): bool {
  return action.groups("factors").length == 0 && !IsSoloJoker()
    && Digits(action.cards) == n.toString()
}

function valid(cards: Card[]): bool {
  if (cards.length == 0) return false
  for (let i = 0; i < cards.length; i++) {
    const card = cards[i]
    if (card.rank == 14 && card.symbol == "X") {
      if (!card.declared || card.declaration < 0 || card.declaration > 13) return false
      if (i == 0 && card.declaration == 0) return false
    } else if (card.declared || (i == 0 && card.rank == 0)) return false
  }
  return true
}

export function onPlay(): void {
  const cards = action.cards
  if (field.length > 0 && cards.length != field[field.length - 1].length) {
    return reject("場と同じ枚数で出してください")
  }
  if (IsSoloJoker()) {
    if (cards[0].declared) return reject("Xの1枚出しでは値を宣言できません")
    return
  }
  if (!valid(cards)) return reject("出す札の宣言と先頭の数字を確認してください")
  const rows = action.groups("factors")
  for (let i = 0; i < rows.length; i++) {
    if (!valid(rows[i].group("base"))) return reject("底の宣言と先頭の数字を確認してください")
    const levels = Exponents(rows[i])
    for (let j = 0; j < levels.length; j++) {
      if (!valid(levels[j])) return reject("指数の空欄、宣言と先頭の数字を確認してください")
    }
  }
  if (field.length == 0) return

  // 先頭0はないので、桁数と同じ長さの文字列の辞書順で比較できる。
  const a = Digits(cards), b = fieldState["number"]
  const greater = a.length == b.length ? a > b : a.length > b.length
  if (a == b || greater == (gameState["revolution"] == "1")) {
    return reject("場の数との大小を確認してください")
  }
}
