import { compute } from '../numbers/compute'
import { compare, scenario, describeResult } from '../rules/samples'
import { compose, draft, numeric, readPlay, writePlay } from '../play/draft'
import { preset, type Action, type MoveRecord } from '../rules/types'
import { ranks } from '../numbers/notation'
import { soloRoom } from '../numbers/lesson'
import { isCut, notation, type Goal, type Grouping, type SetOfPlays, type Play } from './cover'

// Examples have multiple possible groupings. The objective is to plan from
// this hand, not to reconstruct a predetermined sequence.
export const courses = [
  {
    title: '57のあとに上がる',
    hand: '2357QK',
    hint: '57で場を流す手のあとに、札を残り1組にできるか考えましょう。',
  },
  {
    title: '偶数をまとめる',
    hand: '4467789J',
    hint: '偶数を前に並べ、最後に使える7・9・Jを何組に振り分けるか決めましょう。',
  },
  {
    title: '式の右辺に回す',
    hand: '23568T',
    hint: '偶数が多いときは、合成数出しの因数や指数として使ってみましょう。',
  },
  {
    title: 'QKを確保する',
    hand: '23455789QKJ',
    hint: 'まずQKを取っておき、残りを小さな組に分けます。5は複数桁の素数の末尾には使えません。',
  },
  {
    title: '3枚出しの切り札',
    hand: '23345689TJK',
    hint: 'KTJを先に取っておくと、残りの8枚はどんな組にできるでしょう。',
  },
  {
    title: '革命とその後',
    hand: 'A2235679JQK',
    hint: 'A729で革命した場合、同じ枚数の中では小さい数の方が強くなります。',
  },
  {
    title: 'Xを残すか使うか',
    hand: '2456889TQKX',
    hint: 'Xの1枚出しで場を流す手と、ほかの札をまとめるためにXを使う手の両方を比べましょう。',
  },
]
export function handInput(s: string) {
  const hand = s
    .normalize('NFKC')
    .toUpperCase()
    .replace(/[ ,、・·\s]/g, '')
    .replaceAll('1', 'A')
  if (
    !hand.length ||
    hand.length > 14 ||
    Array.from(hand).some((c) => !ranks.includes(c)) ||
    hand.split('X').length > 4
  )
    return ''
  return hand
}
export function planLink(cards: string[], reverse = false) {
  const hand = handInput(cards.map((c) => c[0]).join(''))
  return hand ? '#/learn/plan/' + hand + (reverse ? '/reverse' : '') : ''
}
// Build a playable deal by shuffling verified short declarations. There may
// be many shorter solutions and no answer key is needed to accept a play.
const atoms = [
  '2',
  '3',
  '5',
  '7',
  'J',
  'K',
  'X',
  'A3',
  'A7',
  'A9',
  '23',
  '29',
  '3A',
  '37',
  '4A',
  '43',
  '47',
  '53',
  '57',
  '59',
  '6A',
  '67',
  '7A',
  '73',
  '79',
  '83',
  '89',
  '97',
  'QK',
  'T3',
  'K7',
  'KTJ',
  'A27',
  '239',
  '467',
  '683',
  '827',
  'A729',
  'KTQJ',
]
export function deal(n: number) {
  const deck = ranks.slice(0, -1).repeat(4) + 'XX'
  let cards = ''
  while (cards.length < n) {
    const options = atoms.filter((word) => {
      if (cards.length + word.length > n) return false
      let rest = deck
      for (const c of cards + word) {
        if (!rest.includes(c)) return false
        rest = rest.replace(c, '')
      }
      return true
    })
    cards += options[Math.floor(Math.random() * options.length)]
  }
  return Array.from(cards)
    .sort((a, b) => ranks.indexOf(a) - ranks.indexOf(b))
    .join('')
}
export function read(text: string, hand: string): Action {
  const cards = Array.from(hand)
  const { declared, tokens } = readPlay(
    text,
    cards,
    cards.map((_, i) => i),
    true,
    false,
  )
  const result = draft(tokens, cards, declared, 10, false)
  if (!result.complete) throw new Error('Xの値と札の並びを確認してください。')
  return result.action
}
export type Group = {
  action: Action
  text: string
  take: string
  value: string
  cut: boolean
  flip: boolean
}
export async function check(action: Action, hand: string, revolution: boolean): Promise<Group> {
  const cards = Array.from(hand)
  const { tokens, declared } = compose(cards, action)
  const text = writePlay(tokens, cards, declared, false)
  const rows = await compare(preset(), {
    name: '',
    players: 2,
    scenarios: [{ ...scenario(text), revolution, hand: cards.length }],
  })
  const item = rows[0].at(-1)!
  if (item.error || (item.flags & 255) !== 1)
    throw new Error(
      item.error || item.reason || describeResult(item) + 'です。別の組に分けてみましょう。',
    )
  return {
    action,
    text,
    take: tokens
      .filter(numeric)
      .map((i) => cards[i])
      .join(''),
    value: item.value ?? '',
    cut: !!(item.flags & 256),
    flip: !!(item.flags & 512),
  }
}
export function remaining(hand: string, groups: Group[]) {
  let rest = hand
  for (const group of groups)
    for (const c of group.take) {
      if (!rest.includes(c)) return ''
      rest = rest.replace(c, '')
    }
  return rest
}
export function lesson(hand: string, groups: Group[], reverse: boolean) {
  let revolution = reverse
  let left = hand.length + groups.reduce((n, g) => n + g.take.length, 0)
  const log = groups.map((g): MoveRecord => {
    if (g.flip) revolution = !revolution
    left -= g.take.length
    return {
      seat: 0,
      action: g.action,
      value: g.value,
      penalty: false,
      drawn: [],
      clear: g.cut,
      revolution,
      out: left === 0,
      text: g.text,
    }
  })
  const room = soloRoom(hand, '', { factors: true, revolution })
  room.view.log = log
  room.label = '組み切りの練習'
  return room
}
export interface Search {
  options: Grouping[]
  partial: boolean
  candidates: number
}
const cache = new Map<string, SetOfPlays>()
export async function find(
  hand: string,
  goal: Goal,
  limit: number,
  factors: boolean,
  useX: boolean,
  reverse = false,
): Promise<Search> {
  let partial = false
  const plays: Play[] = []
  for (let count = 1; count <= Math.min(limit, hand.length); count++) {
    const key = hand + '/' + count
    let result = cache.get(key)
    if (!result) {
      result = await compute<SetOfPlays>({ op: 'hand', input: hand, count })
      cache.set(key, result)
      if (cache.size > 32) cache.delete(cache.keys().next().value!)
    }
    if (result.joker)
      plays.push({ text: 'X', values: [], prime: false, special: true, number: 'X' })
    for (const m of result.moves) {
      if (!factors && m.text.includes('=')) continue
      if (!useX && m.values.length) continue
      plays.push(m)
    }
    partial ||= result.partial
  }
  return new Promise((resolve, reject) => {
    const worker = new Worker(new URL('./cover.worker.ts', import.meta.url), { type: 'module' })
    const timeout = setTimeout(() => {
      worker.terminate()
      reject(new Error('探索が長引いています。探す枚数を減らしてください。'))
    }, 7000)
    worker.onerror = () => {
      clearTimeout(timeout)
      worker.terminate()
      reject(new Error('組み合わせを探せません。アプリを開き直してください。'))
    }
    worker.onmessage = ({ data }) => {
      clearTimeout(timeout)
      worker.terminate()
      if (data.error) reject(new Error(data.error))
      else resolve({ ...data.result, partial: partial || data.result.partial })
    }
    worker.postMessage({ hand, plays, goal, reverse })
  })
}
export function hints(plays: Play[]) {
  const cut = plays.find(isCut)
  const formula = plays.find((m) => m.text.includes('='))
  if (cut && plays.length > 1 && isCut(plays[plays.length - 2]))
    return notation(plays[plays.length - 2]) + 'で場を流し、次の1組で上がる形です。'
  if (formula) return '式の右辺でも札を減らせます。場の枚数に数えるのは左辺です。'
  if (plays.some((m) => m.special && m.number === '1729'))
    return '革命を起こしたあとは小さい数が強くなります。'
  if (plays.length === 1) return 'この1組で出し切れます。'
  return '同じ枚数の中で強い組を取っておくと、場を取り返すときに使えます。'
}
