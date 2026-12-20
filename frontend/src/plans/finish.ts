import { face, isCut, ranksUsed, strength, type Play, type SetOfPlays } from './cover'

export type FinishRequest = {
  cards: string
  hand: SetOfPlays
  first: number[]
  soloX: boolean
  reverse: boolean
}

export type Plan = { plays: Play[]; passes: number }
export type Finishes = { immediate?: Play; options: Plan[]; partial: boolean }

type Piece = {
  play: Play
  code: number
  needs: { unit: number; base: number; count: number }[]
  flip: boolean
  size: number
  effort: number
}
type Step = { piece: Piece; risk: number; pass: number }
type Line = Plan & { risk: number; effort: number; groups: number[] }

function compare(a: Line, b: Line) {
  return (
    a.passes - b.passes || a.risk - b.risk || a.plays.length - b.plays.length || a.effort - b.effort
  )
}

// Estimate strength within the same field width. The last play never needs
// to hold the lead. A plain 1729 changes the direction *before* the reply.
function step(piece: Piece, reverse: boolean): Step {
  const { play, flip } = piece
  if (isCut(play)) return { piece, risk: 0, pass: 0 }
  const after = reverse !== flip
  const width = face(play).length
  const extra = play.number.length - width
  const digits = after ? width - extra : extra
  const top = Number('0.' + play.number.slice(0, 6))
  // Even the strongest single can be answered by a lone X.
  const risk = strength(play, after) === 2 ? 1 / width : 1 + (width - digits) / width
  return { piece, pass: 1, risk: risk + (after ? top : 1 - top) / 10 }
}

export function finish(
  { cards, hand, first, soloX, reverse }: FinishRequest,
  budget = 600_000,
): Finishes {
  // A mixed-radix digit counts the remaining copies of one rank. Even 32
  // cards fit exactly in a JS integer, without treating duplicate suits as
  // distinct branches or using a signed 32-bit mask.
  const ranks = new Map<string, { unit: number; base: number }>()
  let unit = 1
  for (const rank of new Set(cards)) {
    const base = cards.split(rank).length
    ranks.set(rank, { unit, base })
    unit *= base
  }
  const full = unit - 1
  const allowed = new Set(first)
  const pieces = hand.moves.slice()
  if (hand.joker) {
    if (soloX) allowed.add(pieces.length)
    pieces.push({ text: 'X', number: 'X', special: true, prime: false, values: [] })
  }

  // The same cards may be a cut, a revolution or an ordinary equation.
  // Keep a separate representative for each effect and direction, and a
  // simple spelling for finishing. Filters constrain only the first play.
  const leads = new Map<number, Step>()
  const next = [new Map<number, Step>(), new Map<number, Step>()]
  const closing = new Map<number, Piece>()
  let immediate: Piece | undefined
  function offer(set: Map<number, Step>, candidate: Step) {
    const { piece, risk } = candidate
    const key = piece.code * 2 + Number(piece.flip)
    const old = set.get(key)
    if (!old || risk < old.risk || (risk === old.risk && piece.effort < old.piece.effort))
      set.set(key, candidate)
  }
  pieces.forEach((play, i) => {
    const used = ranksUsed(play)
    const needs = Array.from(new Set(used), (rank) => ({
      ...ranks.get(rank)!,
      count: used.split(rank).length - 1,
    }))
    const code = needs.reduce((sum, n) => sum + n.unit * n.count, 0)
    const effort = play.text.length + play.values.length * 2
    const piece = {
      play,
      code,
      needs,
      size: used.length,
      effort,
      flip: play.special && play.number === '1729',
    }
    if (code === full) {
      if (allowed.has(i) && (!immediate || effort < immediate.effort)) immediate = piece
      return
    }
    if (effort < (closing.get(code)?.effort ?? Infinity)) closing.set(code, piece)
    for (const direction of [false, true]) {
      const item = step(piece, direction)
      offer(next[Number(direction)], item)
      if (allowed.has(i) && direction === reverse) offer(leads, item)
    }
  })

  function ordered(set: Map<number, Step>) {
    return [...set.values()].sort(
      (a, b) => a.pass - b.pass || b.piece.size - a.piece.size || a.risk - b.risk,
    )
  }
  const choices = next.map(ordered)
  const memo = new Map<number, Line | undefined>()
  let partial = false
  function prepend({ piece, risk, pass }: Step, tail: Line): Line {
    return {
      plays: [piece.play, ...tail.plays],
      passes: pass + tail.passes,
      risk: risk + tail.risk,
      effort: piece.effort + tail.effort,
      groups: [piece.code, ...tail.groups],
    }
  }
  function solve(rest: number, direction: boolean, streak: number): Line | undefined {
    const key = (rest * 2 + Number(direction)) * 3 + streak
    if (memo.has(key)) return memo.get(key)
    const last = closing.get(rest)
    if (last && !(streak === 2 && last.play.text === 'X')) {
      const line = { plays: [last.play], groups: [rest], passes: 0, risk: 0, effort: last.effort }
      memo.set(key, line)
      return line
    }
    let best: Line | undefined
    for (const move of choices[Number(direction)]) {
      if (best && move.pass > best.passes) break
      if (--budget < 0) {
        partial = true
        break
      }
      const { code, needs, play, flip } = move.piece
      const consecutive = play.text === 'X' ? streak + 1 : 0
      if (
        consecutive >= 3 ||
        code >= rest ||
        needs.some((n) => Math.floor(rest / n.unit) % n.base < n.count)
      )
        continue
      const tail = solve(rest - code, direction !== flip, consecutive)
      if (!tail) continue
      const line = prepend(move, tail)
      if (!best || compare(line, best) < 0) best = line
    }
    memo.set(key, best)
    return best
  }

  const lines = new Map<string, Line>()
  for (const move of ordered(leads)) {
    const { code, play, flip } = move.piece
    const tail = solve(full - code, reverse !== flip, Number(play.text === 'X'))
    if (!tail) continue
    const line = prepend(move, tail)
    const key = line.groups.sort((a, b) => a - b).join(',')
    const old = lines.get(key)
    if (!old || compare(line, old) < 0) lines.set(key, line)
  }
  const options = [...lines.values()]
    .sort(compare)
    .slice(0, 3)
    .map(({ plays, passes }) => ({ plays, passes }))
  return { immediate: immediate?.play, options, partial }
}
