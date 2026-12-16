import { extraDrawLabel, draft, readPlay } from '../play/draft'
import { isClassic, type DrawEffect, type Field, type Settings } from './types'

export type Prior = { text: string; seat: number; clear: boolean; revolution: boolean }
export type Scenario = {
  history?: Prior[]
  turn?: number
  fieldSeat?: number
  play: string
  field: string
  revolution: boolean
  drew: boolean
  all: boolean
  hand: number | null
  remaining: number
  expect: string
}

export type Context = Omit<Scenario, 'play' | 'field' | 'expect'> & { players: number }
export function initialContext(players = 2): Context {
  return { players, revolution: false, drew: false, all: false, hand: null, remaining: 32 }
}

export interface Suite {
  name: string
  players: number
  scenarios: Scenario[]
}

export type Result = DrawEffect & {
  trace?: string[]
  flags: number
  error?: string
  reason?: string
  value?: string
  penalty?: number
}

export function scenario(play = '', field = ''): Scenario {
  return {
    play,
    field,
    revolution: false,
    drew: false,
    all: false,
    hand: null,
    remaining: 32,
    expect: '',
  }
}

export const scenarios = [
  {
    label: '素数と特殊役',
    rows: [scenario('QK'), scenario('57'), scenario('A729'), scenario('X')],
  },
  {
    label: '大きい数と革命',
    rows: [
      scenario('23', 'A9'),
      scenario('23', '47'),
      { ...scenario('23', '47'), revolution: true },
    ],
  },
  {
    label: '合成数と式',
    rows: [
      scenario('6'),
      scenario('6=2*3'),
      scenario('6=2*5'),
      scenario('32=2^5'),
      scenario('6=X*3|X=2'),
    ],
  },
  {
    label: '手札とドロー',
    rows: [
      scenario('47'),
      { ...scenario('47'), all: true },
      { ...scenario('47'), drew: true, remaining: 0 },
    ],
  },
  {
    label: '普通の大富豪',
    rows: [
      scenario('8'),
      scenario('7h8h9h'),
      scenario('3s', 'X'),
      scenario('9s9h9d9c'),
      scenario('5c', '7h'),
    ],
  },
  {
    label: '出し札の履歴',
    rows: [
      {
        ...scenario('7c', '5h'),
        history: [
          { text: '3h', seat: 0, clear: false, revolution: false },
          { text: '5h', seat: 1, clear: false, revolution: false },
        ],
      },
      {
        ...scenario('7h', '5h'),
        history: [
          { text: '3h', seat: 0, clear: false, revolution: false },
          { text: '5h', seat: 1, clear: false, revolution: false },
        ],
      },
      { ...scenario('QK'), history: [{ text: 'J', seat: 1, clear: true, revolution: false }] },
      { ...scenario('57'), history: [{ text: '57', seat: 0, clear: true, revolution: false }] },
    ],
  },
]

export function firstSuite(classic = false): Suite {
  return { name: '', players: 2, scenarios: structuredClone(scenarios[classic ? 4 : 0].rows) }
}

export const normalize = (s: string) =>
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
  const size = row.all ? hand.length : (row.hand ?? Math.max(hand.length, settings.handSize))
  if (!Number.isInteger(size) || size < hand.length || size > 128)
    throw new Error('手札枚数は出す札を含めて' + hand.length + '〜128枚です。')
  if (!Number.isInteger(row.remaining) || row.remaining < 0 || row.remaining > 1024)
    throw new Error('山札は0〜1024枚で指定してください。')
  const turn = row.turn ?? 0
  const fieldSeat = row.fieldSeat ?? (turn === 0 ? 1 : 0)
  if (row.field && fieldSeat === turn) throw new Error('場に出した席を手番の人と別にしてください。')
  const history = row.history?.map(({ text, seat, clear, revolution }, i) => {
    const cards = parseCards(text)
    if (!cards.length || cards.length > 128)
      throw new Error('履歴' + (i + 1) + 'の札を1〜128枚にしてください。')
    return { cards, seat, clear, revolution }
  })
  return {
    action,
    history,
    turn,
    field: fieldOf(row.field, settings, fieldSeat),
    hand: size,
    drew: row.drew,
    revolution: row.revolution,
    remaining: row.remaining,
  }
}

export const wants = [
  ['accept', '受理'],
  ['penalty', '誤宣言'],
  ['reject', '拒否'],
  ['cut', '場流し'],
  ['flip', '革命'],
  ['reverse', '逆回り'],
  ['skip', '1人飛ばす'],
  ['again', '連続手番'],
  ['end', '終局'],
  ['extra', '追加ドロー'],
] as const

export function describeResult(r: Result) {
  if (r.error) return '局面エラー'
  if ((r.flags & 255) === 2) return '誤宣言・' + r.penalty + '枚'
  return [describe(r.flags), extraDrawLabel(r)].filter(Boolean).join('・')
}

export function meets(result: Result, want: string) {
  if (!want) return true
  if (result.error) return false
  if (want.startsWith('=')) return want === '=' + describeResult(result)
  const verdict = result.flags & 255
  if (want === 'reject') return verdict === 128
  if (want === 'penalty') return verdict === 2
  if (verdict !== 1) return false
  if (want === 'extra') return result.drawTo != null
  if (want === 'accept') return true
  const bit = wants.findIndex(([key]) => key === want) - 3
  return bit >= 0 && !!(result.flags & (want === 'cut' ? 256 | 4096 : 256 << bit))
}

export async function compare(settings: Settings, input: Suite) {
  const samples = input.scenarios.map((row, i) => {
    try {
      return sample(row, settings)
    } catch (e) {
      throw new Error(i + 1 + '行目　' + (e as Error).message)
    }
  })
  return new Promise<Result[][]>((resolve, reject) => {
    const worker = new Worker(new URL('./trial.worker.ts', import.meta.url), { type: 'module' })
    function stop() {
      clearTimeout(timer)
      worker.terminate()
    }
    const timer = setTimeout(() => {
      stop()
      reject(new Error('判定の時間を超えました。局面を減らして試してください。'))
    }, 15000)
    worker.onerror = () => {
      stop()
      reject(new Error('判定を開始できません。接続を確認して再試行してください。'))
    }
    worker.onmessage = ({ data }) => {
      stop()
      if (data.error) reject(new Error(data.error))
      else resolve(data.data)
    }
    worker.postMessage({ op: 'compare', trace: true, settings, players: input.players, samples })
  })
}
export function describe(code: number): string {
  const verdict = code & 255
  if (verdict === 2) {
    const penalty = (code >>> 21) & 255
    return penalty ? '誤宣言・' + (penalty - 1) + '枚' : '誤宣言'
  }
  if (verdict !== 1) return '出せません'
  const effects = ['受理']
  for (const [i, effect] of [
    '場流し',
    '革命',
    '逆回り',
    '1人飛ばす',
    '連続手番',
    '終局',
  ].entries()) {
    if (code & (256 << i)) effects.push(effect)
  }
  return effects.join('・')
}
