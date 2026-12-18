// 名前付きルール「ダウト」v1。組み込みは docs/rule-api.md を参照。
const ranks = ["A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K"]

export function onStart(): void {
  gameState["claim"] = ranks[0]
  let seat = 0
  while (deck.length > 0) {
    deck[0].move(players[seat])
    seat = (seat + 1) % players.length
  }
}

export function IsPlaying(): bool {
  return !IsChecking() && !IsRevealing()
}

export function IsChecking(): bool {
  return fieldState["question"] != ""
}

export function IsRevealing(): bool {
  return fieldState["result"] != ""
}

export function InProgress(): bool {
  return currentPlayer.active
}

export function MyTurn(): bool {
  const me = viewer.player
  return InProgress() && me != null && me.seat == currentPlayer.seat
}

export function CanPlay(): bool {
  return IsPlaying() && form.cards.length == 1
}

function put(card: Card): void {
  card.move(field)
  fieldState["question"] = "この宣言を疑いますか？"
  nextTurn()
}

export function onPlay(): void {
  if (!IsPlaying() || action.cards.length != 1) return reject()
  put(action.cards[0])
  return accept(gameState["claim"])
}

function author(): Player {
  // 時間切れで置いた札も、出した席はその手に記録される。
  return field[field.length - 1].player!
}

export function ClaimLabel(): string {
  return author().name + "の宣言"
}

export function Collector(): string {
  return currentPlayer.name + "が場札" + field.length.toString() + "枚を引き取ります。"
}

function nextActive(seat: i32): Player {
  for (let i = 1; i < players.length; i++) {
    const p = players[(seat + i) % players.length]
    if (p.active) return p
  }
  return players[seat]
}

// 確認が済んだ札ごとに1回だけ進める。場札を引き取っても宣言の順番は続く。
function resumePlay(lead: Player): void {
  const index = ranks.indexOf(gameState["claim"])
  gameState["claim"] = ranks[(index + 1) % ranks.length]
  fieldState["question"] = ""
  nextTurn(lead)
}

function advanceCheck(): void {
  const owner = author()
  const next = nextActive(currentPlayer.seat)
  if (next.seat == owner.seat) {
    // 全員が見送った。伏せ札を残し、出した人の次席から再開する。
    resumePlay(nextActive(owner.seat))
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
  const lied = top[0].rank != ranks.indexOf(gameState["claim"]) + 1
  const loser = lied ? owner : currentPlayer
  const winner = lied ? currentPlayer : owner
  fieldState["question"] = ""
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
  resumePlay(lead.active ? lead : nextActive(lead.seat))
}

export function Collect(): void {
  if (!IsRevealing()) return reject()
  collectPile()
}

export function onView(): void {
  const me = viewer.player
  // ダウトで公開するのは直前の1枚だけ。それ以前の札は本人だけが見られる。
  const covered = IsRevealing() ? field.length - 1 : field.length
  for (let i = 0; i < covered; i++) {
    const play = field[i]
    if (me != null && me.seat == play.player!.seat) continue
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
      resumePlay(nextActive(player.seat))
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
