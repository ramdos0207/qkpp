export function onPlay(): void {
  if (!IsSoloJoker()) return
  Cut()
  if (playerState["singleJokers"] == "2") return accept("disqualified")
  return accept()
}

// 上がりの判定より先に処理する。ドローと他の席の退出は手番を区切らない。
export function onResolve(): void {
  if (action.id == "draw" || (action.id == "$leave" && currentPlayer.active)) return
  if (action.tag == "disqualified") {
    playerState["singleJokers"] = ""
    disqualify(currentPlayer)
    PlaceLast(currentPlayer)
  } else if (action.id == "play" && IsSoloJoker() && currentPlayer.hand.length > 0) {
    playerState["singleJokers"] = playerState["singleJokers"] == "1" ? "2" : "1"
  } else {
    playerState["singleJokers"] = ""
  }
}

export function ShowJokers(player: Player): bool {
  return player.state["singleJokers"] != ""
}

export function JokerWarning(): bool {
  return playerState["singleJokers"] == "2"
}

export function JokerOut(player: Player): bool {
  return player.disqualified
}
