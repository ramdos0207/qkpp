export function OnLeave(player: Player): void {
  PlaceLast(player)
}

// 退出と失格は先に抜けた人から下位を割り当て、finish で確定する。
export function PlaceLast(player: Player): void {
  let rank = players.length
  for (let i = 0; i < players.length; i++) {
    if (players[i].state["leftPlace"] != "") rank--
  }
  player.state["leftPlace"] = rank.toString()
}

export function onResolve(): void {
  if (currentPlayer.active && currentPlayer.hand.length == 0) place(currentPlayer)

  let remaining = 0, finished = 0
  for (let i = 0; i < players.length; i++) {
    const p = players[i]
    if (p.active) remaining++
    else if (p.state["leftPlace"] == "") finished++
  }
  if (remaining > 1) return

  const places = new Array<i32>()
  for (let i = 0; i < players.length; i++) {
    const p = players[i]
    const left = p.state["leftPlace"]
    if (left != "") places.push(I32.parseInt(left))
    else if (p.active) places.push(finished + 1)
    else places.push(p.place)
  }
  finish(places)
}
