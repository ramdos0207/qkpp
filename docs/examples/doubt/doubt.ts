// 名前付きルール「ダウト」v1。組み込みは docs/rule-api.md を参照。
export function onStart(): void {
  let seat = 0
  while (deck.length > 0) {
    deck[0].move(players[seat])
    seat = (seat + 1) % players.length
  }
}

export function IsPlaying(): bool {
  return fieldState["phase"] == ""
}

export function IsChecking(): bool {
  return fieldState["phase"] == "check"
}

export function IsRevealing(): bool {
  return fieldState["phase"] == "open"
}

function rankName(n: i32): string {
  if (n == 1) return "A"
  if (n == 11) return "J"
  if (n == 12) return "Q"
  if (n == 13) return "K"
  return n.toString()
}

export function NextRank(): string {
  return rankName(field.length % 13 + 1)
}

export function CanPlay(): bool {
  return IsPlaying() && form.cards.length == 1
}

function put(card: Card): void {
  const claim = NextRank()
  card.move(field)
  // 時間切れで自動的に置いた札も、誰が置いたかを記録する。
  field[field.length - 1].state["seat"] = currentPlayer.seat.toString()
  fieldState["claim"] = claim
  fieldState["phase"] = "check"
  nextTurn()
}

export function onPlay(): void {
  if (!IsPlaying() || action.cards.length != 1) return reject()
  put(action.cards[0])
  return accept(fieldState["claim"])
}

function author(): Player {
  const top = field[field.length - 1]
  return players[I32.parseInt(top.state["seat"])]
}

function nextActive(seat: i32): Player {
  for (let i = 1; i < players.length; i++) {
    const p = players[(seat + i) % players.length]
    if (p.active) return p
  }
  return players[seat]
}

function advanceCheck(): void {
  const owner = author()
  const next = nextActive(currentPlayer.seat)
  if (next.seat == owner.seat) {
    // 全員が見送った。伏せ札を残し、出した人の次席から再開する。
    fieldState["phase"] = ""
    nextTurn(nextActive(owner.seat))
  } else {
    nextTurn(next)
  }
}

export function Pass(): void {
  if (!IsChecking()) return reject()
  advanceCheck()
}

export function Doubt(): void {
  if (!IsChecking()) return reject()
  const owner = author()
  const top = field[field.length - 1]
  const lied = rankName(top[0].rank) != fieldState["claim"]
  const loser = lied ? owner : currentPlayer
  const winner = lied ? currentPlayer : owner
  top.state["open"] = "1"
  fieldState["phase"] = "open"
  fieldState["lead"] = winner.seat.toString()
  fieldState["result"] = lied ? "ダウト成功" : "ダウト失敗"
  nextTurn(loser)
  return accept(fieldState["result"])
}

function collectPile(): void {
  // 最後の札を移すと fieldState が消えるため、先に次の先手を読む。
  const lead = players[I32.parseInt(fieldState["lead"])]
  while (field.length > 0) {
    if (currentPlayer.active) field[0][0].move(currentPlayer)
    else field[0][0].move(discard)
  }
  nextTurn(lead.active ? lead : nextActive(lead.seat))
}

export function Collect(): void {
  if (!IsRevealing()) return reject()
  collectPile()
}

export function onView(): void {
  const me = viewer.player
  for (let i = 0; i < field.length; i++) {
    const play = field[i]
    if (play.state["open"] == "1") continue
    if (me != null && me.seat.toString() == play.state["seat"]) continue
    play[0].hide()
  }
  for (let i = 0; i < discard.length; i++) discard[i].hide()
}

export function onTimeup(): void {
  if (IsPlaying()) put(currentPlayer.hand[0])
  else if (IsChecking()) advanceCheck()
  else collectPile()
}

export function OnLeave(player: Player): void {
  if (IsChecking()) {
    if (player.seat == author().seat) {
      fieldState["phase"] = ""
      nextTurn(nextActive(player.seat))
    } else if (player.seat == currentPlayer.seat) {
      advanceCheck()
    }
  } else if (IsRevealing() && player.seat == currentPlayer.seat) {
    collectPile()
  }
}

export function onResolve(): void {
  let remaining = 0
  let last = -1, winner = -1
  for (let i = 0; i < players.length; i++) {
    if (!players[i].active) continue
    remaining++
    last = i
    // 最後の1枚が疑われている間は、まだ勝ちにしない。
    if (IsPlaying() && players[i].hand.length == 0) winner = i
  }
  if (remaining == 1) winner = last
  if (winner < 0) return

  const places = new Array<i32>()
  for (let i = 0; i < players.length; i++) {
    places.push(i == winner ? 1 : players[i].active ? 2 : remaining + 1)
  }
  finish(places)
}

export function PlayNotation(): string {
  return "宣言(" + action.tag + ")"
}

export function DoubtNotation(): string {
  return action.tag
}
