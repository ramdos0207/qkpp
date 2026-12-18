import type { Action, Factor } from './types'

// Physical card order is also the order of X declarations and discards.
export function factorLevels(f: Factor) {
  return f.exponent.length ? [f.cards, f.exponent, ...(f.tower ?? [])] : [f.cards]
}

export function playedCards(action: Action) {
  return [...(action.cards ?? []), ...(action.factors ?? []).flatMap(factorLevels).flat()]
}

export function factorText(factors: Factor[] = [], render = (cards: string[]) => cards.join('')) {
  return factors.map((f) => factorLevels(f).map(render).join('^')).join('*')
}

export function actionKey(action: Action) {
  return JSON.stringify([
    action.type,
    action.cards ?? [],
    action.jokers ?? [],
    (action.factors ?? []).map(factorLevels),
  ])
}
