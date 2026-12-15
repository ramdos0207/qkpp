import type { Action } from '../rules/types'
import { compute, type Wildcards } from './compute'
import { digits, normalize, ranks, sequence, thousandAndOne } from './notation'

// A square means exactly one physical rank from A to K. It does not mean
// an X with a freely chosen declaration. In particular there is no zero.
export const square = '□'
const ordinary = ranks.slice(0, -1)
const tails = 'A379JK'
export const customLimit = 50
export const catalogue = [
  {
    title: '2枚出し',
    description: '先頭を決め、後ろに置ける札を探します。末尾の候補はA・3・7・9・J・Kです。',
    shapes: Array.from('QT2384A9675JK', (s) => s + square),
    recall: 'pair',
  },
  {
    title: 'JかKで終える',
    description: 'JやKで終わる2枚出しを、前に置く札で覚えます。絵札どうしで4桁も作れます。',
    shapes: ['□J', '□K'],
    recall: 'faces',
  },
  {
    title: '偶数と5をまとめて使う',
    description: '2・4・5・6・8・T・Qは2桁以上の素数の末尾に置けません。2枚ずつ使う組を覚えます。',
    shapes: [
      '82□',
      '88□',
      '64□',
      '22□',
      '85□',
      'QT□',
      '42□',
      '48□',
      'Q2□',
      'T6□',
      '4Q□',
      '6Q□',
      '46□',
    ],
    recall: 'even',
  },
  {
    title: '絵札を使う3枚出し',
    description: '3枚のうち2枚を絵札にして、間や先頭を入れ替えます。数字の札も候補です。',
    shapes: ['K□J', 'K□K', 'Q□J', 'Q□K', 'T□J', '□JJ', '□TJ', '□TK', '□KJ', '□QK', '□QJ', '□KK'],
    recall: 'faces',
  },
  {
    title: '4枚以上に挑戦',
    description: '同じ長い並びで作れる数を比べます。よく使う並びは、自分の覚え方を残せます。',
    shapes: ['464□', '886□', '642□', 'K□QJ', 'KJQ□', 'KK□J', '□KKJ', 'Q□KK', '8642□', '664422□'],
    recall: 'mix',
  },
]

export const shapes = catalogue.flatMap((item) => item.shapes)
export function category(shape: string) {
  const found = catalogue.findIndex((item) => item.shapes.includes(shape))
  return found < 0 ? catalogue.length : found
}

// These are memory aids after a round. Primality always comes from the
// same local mathematical engine used by QK++'s number lookup.
const tips: Record<string, string> = {
  'Q□': '127と1213。Qの後ろは7かKです。QKは2枚出しの素数で最大です。',
  'T□': '101・103・107・109は四つ子素数です。絵札で終える1013も加えましょう。',
  '2□': '2の後に3か9を置くと2桁、Jを置くと3桁になります。8の後でも同じ3枚です。',
  '8□': '83・89・811。2の後ろに使えた3・9・Jを、8の後ろにも置けます。',
  '3□': '3からは31・37と311・313。Jの11、Kの13はそれぞれ1枚です。',
  '4□': '41・43・47をまとめて覚えます。49は7²で合成数です。',
  'A□': '11と13はJとKだけでも出せます。113にもAKとJ3の2通りがあります。',
  '9□': '97は2桁で最大の素数です。Jを置いた911なら、同じ2枚でもさらに大きくなります。',
  '6□': '61・67・613。611は13 × 47です。6の後ろに絵札を置くならKです。',
  '7□': '71・73・79をまとめます。77は7 × 11で合成数です。',
  '5□': '素数は53と59です。57は合成数ですが、標準ルールでは場を流せます。',
  'J□': 'Jで始まる2枚出しの素数は113だけです。AKでも113を作れます。',
  'K□': '131・137・139。133は7 × 19、1313は13 × 101です。',
  '□J': '前に置けるのは2と3、8と9の隣り合う2組です。',
  '□K': '数字の札ならA・3・6、絵札ならT・Qが前に置けます。',
  '82□': '821・823・827・829は四つ子素数です。最後がA・3・7・9ならすべて素数です。',
  '88□': '881・883・887。889は7 × 127なので末尾の9だけ外します。',
  '64□': '641・643・647。88で始まるときと同じ3枚です。',
  '46□': '461・463・467。64の順でも末尾のA・3・7が使えます。',
  '22□': '223・227・229に、Kで終わる2213を加えましょう。85にも同じ4枚を置けます。',
  '85□': '853・857・859・8513の4通りです。5を残さずに済みます。',
  'QT□': '12101・12107・12109の3通りに加えて、Kなら6桁の121013です。',
  'K□J': '同じ3枚でもKとJの間に絵札を置くと6桁になります。KKJは3枚出しの素数で最大です。',
  'K□QJ': 'Tを挟む13101211と、Jを挟む13111211の2通りです。',
  '642□': '6・4・2と2ずつ下がる偶数を並べます。Aなら6421、7なら6427です。',
  '8642□': '8から2まで偶数を降順に置き、最後は3かJです。',
  '664422□': '6、4、2を2枚ずつ並べた後、最後に7を置けます。',
}

export function tip(shape: string) {
  return tips[shape] ?? ''
}

export function parseShape(raw: string) {
  const shape = normalize(raw).replaceAll('1', 'A').replace(/[?_]/g, square)
  if (
    shape.length < 2 ||
    shape.length > 8 ||
    !/^[A2-9TJQK□]+$/.test(shape) ||
    shape.split(square).length !== 2
  )
    return ''
  for (const c of shape) if (shape.split(c).length > 5) return ''
  return shape
}

export function withHole(cards: string, index = cards.length - 1) {
  if (!/^[A2-9TJQK]{2,8}$/.test(cards) || index < 0 || index >= cards.length) return ''
  return parseShape(cards.slice(0, index) + square + cards.slice(index + 1))
}

export function familyLink(shape: string) {
  return '#/learn/families/' + shape.replace(square, '_')
}

export function spelling(shape: string, numeric: boolean) {
  return numeric ? Array.from(shape, digits).join('・') : shape
}

export function teachingText(text: string, numeric: boolean) {
  if (!numeric) return text
  return text.replace(/[A2-9TJQK]*[ATJQK][A2-9TJQK]*/g, (name) => spelling(name, true))
}

export type Member = { rank: string; cards: string; number: string; prime: boolean }
export type Family = {
  shape: string
  hand: string
  all: Member[]
  primes: Member[]
}

export async function family(shape: string, math = compute<Wildcards>): Promise<Family> {
  if (!shape || shape !== parseShape(shape))
    throw new Error('A〜Kと□を使い、□を1つ含む2〜8枚を指定してください。')
  const fixed = shape.replace(square, '')
  const candidates = Array.from(ordinary).filter((rank) => fixed.split(rank).length <= 4)
  const { matches } = await math({ op: 'number', input: shape.replace(square, 'X') })
  const valid = new Set(matches.map((m) => m.values[0]))
  const all = candidates.map((rank) => {
    const cards = shape.replace(square, rank)
    return { rank, cards, number: digits(cards), prime: valid.has(ordinary.indexOf(rank) + 1) }
  })
  const offered = candidates.filter((rank) => !shape.endsWith(square) || tails.includes(rank))
  return { shape, hand: fixed + offered.join(''), all, primes: all.filter((m) => m.prime) }
}

// Even equal numbers can be two different plays. For this exercise the
// fixed ranks must match the prompt and every card must be in the hand.
export function submitted(group: Family, action: Action) {
  const cards = sequence(action.cards ?? [])
  if (action.type !== 'play' || action.factors?.length || action.jokers?.length)
    throw new Error('式やXは使いません。□に入る札を選び、ほかの札と一緒に出してください。')
  if (cards.length !== group.shape.length)
    throw new Error('□に入る1枚と固定の札を合わせて、' + group.shape.length + '枚出してください。')
  const item = group.all.find((m) => m.cards === cards)
  if (!item) throw new Error('固定の札の並びが違います。卓の並びに合わせてください。')
  let rest = group.hand
  for (const c of cards) {
    if (!rest.includes(c)) throw new Error('使える札の枚数を超えています。選び直してください。')
    rest = rest.replace(c, '')
  }
  return item
}

// Called only for known composites. A multiple of 7, 11 or 13 may itself
// equal that prime for short answers, which would not be a counterexample.
export function explanation(member: Pick<Member, 'number' | 'prime'>, factorsShown = false) {
  if (member.prime) return ''
  const n = member.number
  if (n === '57')
    return (factorsShown ? '' : '57 = 3 × 19。') + '標準では場を流せますが、素数ではありません。'
  if (n === '1729')
    return (
      (factorsShown ? '' : '1729 = 7 × 13 × 19。') +
      '標準では革命を起こせますが、素数ではありません。'
    )
  if (/[02468]$/.test(n)) return '一の位が偶数なので2で割れます。'
  if (n.endsWith('5')) return '一の位が5なので5で割れます。'
  const sum = Array.from(n, Number).reduce((a, b) => a + b, 0)
  if (!(sum % 3)) return '各桁の和が' + sum + 'なので3で割れます。'
  if (n.length <= 3 && factorsShown) return ''
  const { diff } = thousandAndOne(n)
  for (const divisor of [7, 11, 13])
    if (!(diff % divisor))
      return n.length > 3
        ? '1001チェックの差が' + diff + 'なので' + divisor + 'で割れます。'
        : n + ' = ' + divisor + ' × ' + Number(n) / divisor + 'です。'
  return ''
}
