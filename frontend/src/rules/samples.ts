import { TrialSession } from './trial-session'
import { draft, readPlay } from '../play/draft'
import { isClassic, type Field, type Settings } from './types'

export type Scenario = {
  play: string
  field: string
  revolution: boolean
  drew: boolean
  hand: number
  remaining: number
  expect: Expectation
}

export type Result = {
  trace?: string[]
  flags: number
  error?: string
  reason?: string
  value?: string
  penalty?: number
}

const normalize = (s: string) =>
  s
    .normalize('NFKC')
    .toUpperCase()
    .replace(/[\s・·]/g, '')
    .replaceAll('×', '*')
    .replaceAll('♠', 'S')
    .replaceAll('♥', 'H')
    .replaceAll('♦', 'D')
    .replaceAll('♣', 'C')

// Preserve the identity and order of repeated cards when reusing the
// same expression parser as the live hand. Bare ranks default to spades.
export function parseCards(input: string) {
  const s = normalize(input)
  const cards: string[] = []
  for (let i = 0; i < s.length; i++) {
    let rank = s[i]
    if (rank === 'X') {
      cards.push('X')
      continue
    }
    if (rank === '1') rank = 'A'
    if (rank === '0') rank = 'T'
    if (!'A23456789TJQK'.includes(rank))
      throw new Error('札に使えるのはA〜K、Xとスートのs・h・d・cです。')
    const suit = s[i + 1] && 'SHDC'.includes(s[i + 1]) ? s[++i].toLowerCase() : 's'
    cards.push(rank + suit)
  }
  return cards
}

export function declaration(input: string, settings: Settings) {
  const [body, ...assignments] = normalize(input).replace(/#$/, '').split('|')
  const hand = body.split(/[=*^]/).flatMap(parseCards)
  const text = [body.replace(/[SHDC]/g, ''), ...assignments].join('|')
  const classic = isClassic(settings)
  const { tokens, declared } = readPlay(
    text,
    hand,
    hand.map((_, i) => i),
    true,
    classic,
  )
  const played = draft(tokens, hand, declared, settings.base, classic)
  if (!played.complete) {
    throw new Error(
      played.leadingZero
        ? '数の先頭は0にできません。宣言を直してください。'
        : 'Xの値と式を確認してください。X7|X=5 のように指定できます。',
    )
  }
  return { hand, action: played.action }
}

export function fieldOf(text: string, settings: Settings, seat = 1): Field | null {
  if (!text.trim()) return null
  const { action } = declaration(text, settings)
  if (action.factors?.length) throw new Error('場の札には式の左辺だけを指定してください。')
  return { cards: action.cards!, jokers: action.jokers!, seat, stair: false, value: '' }
}

export function sample(row: Scenario, settings: Settings) {
  const { action, hand } = declaration(row.play, settings)
  const size = row.hand
  if (!Number.isInteger(size) || size < hand.length || size > 128)
    throw new Error('手札枚数は出す札を含めて' + hand.length + '〜128枚です。')
  if (!Number.isInteger(row.remaining) || row.remaining < 0 || row.remaining > 1024)
    throw new Error('山札は0〜1024枚で指定してください。')
  return {
    action,
    field: fieldOf(row.field, settings),
    hand: size,
    drew: row.drew,
    revolution: row.revolution,
    remaining: row.remaining,
  }
}

export const expectations = {
  accept: '受理',
  penalty: '誤宣言',
  reject: '拒否',
  cut: '場流し',
  flip: '革命',
}
type Expectation = '' | keyof typeof expectations

export function describeResult(r: Result) {
  if (r.error) return '局面エラー'
  if ((r.flags & 255) === 2) return '誤宣言・' + r.penalty + '枚'
  if ((r.flags & 255) !== 1) return '出せません'
  const effects = ['受理']
  if (r.flags & 256) effects.push('場流し')
  if (r.flags & 512) effects.push('革命')
  return effects.join('・')
}

export function meets(result: Result, want: Expectation) {
  if (!want) return true
  if (result.error) return false
  const verdict = result.flags & 255
  if (want === 'reject') return verdict === 128
  if (want === 'penalty') return verdict === 2
  if (verdict !== 1) return false
  if (want === 'accept') return true
  return !!(result.flags & (want === 'cut' ? 256 : 512))
}

export async function compare(settings: Settings, players: number, rows: Scenario[]) {
  const samples = rows.map((row, i) => {
    try {
      return sample(row, settings)
    } catch (e) {
      throw new Error(i + 1 + '行目　' + (e as Error).message)
    }
  })
  return new TrialSession().ask<[Result, Result][]>('compare', {
    trace: true,
    settings,
    players,
    samples,
  })
}
