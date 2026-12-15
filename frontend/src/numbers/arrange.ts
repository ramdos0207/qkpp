import { compute } from './compute'
import { digits, normalize, ranks, sequence } from './notation'
import type { Action } from '../rules/types'

// Each exercise is a multiset, not an answer. The strongest declaration
// can change when the player switches to a revolution or declares an X.
export const orderCourses = [
  { title: '2枚の順を変える', hands: ['37', 'A3', 'A7', '79', 'AK', '3J'] },
  { title: '3枚と偶数札', hands: ['467', '24A', '28A', '46A', '49Q', '4QK'] },
  { title: '絵札の位置', hands: ['6JQ', 'JKK', 'QKK', 'TJK', 'JJQK', 'TJQK'] },
  { title: '4枚から6枚', hands: ['4469', '688A', '246A', 'A279', '23468', '244667'] },
  { title: 'Xの使い方', hands: ['7X', 'KX', '28X', 'TQX', '246X', '4QKX'] },
  { title: '素数があるか見極める', hands: ['49', '57', '257', '4468', 'TTJK', 'TQK'] },
]

export function canonical(text: string) {
  return Array.from(text)
    .sort((a, b) => ranks.indexOf(a) - ranks.indexOf(b))
    .join('')
}

export function arrangeHand(raw: string) {
  const s = normalize(raw).replaceAll('1', 'A')
  if (!/^[A2-9TJQKX]{2,6}$/.test(s)) return ''
  const counts = Array.from(s, (c) => s.split(c).length - 1)
  if (counts.some((n) => n > 4)) return ''
  // Every accepted input can be exhaustively checked: 6! = 720 or
  // 4! times 14 joker values = 336, under the worker's 1024-result cap.
  if (s.includes('X') && (s.length > 4 || s.split('X').length > 2)) return ''
  return canonical(s)
}

export const orderHands = orderCourses.flatMap((g) => g.hands.map(canonical))
export function arrangeLink(hand: string) {
  return '#/learn/arrange/' + arrangeHand(hand)
}

export type Play = { number: string; text: string; values: number[]; prime: boolean }
type Search = { moves: Play[]; partial: boolean }
export type Arrangement = { hand: string; reverse: boolean; options: Play[] }
export async function arrange(
  hand: string,
  reverse: boolean,
  math = compute<Search>,
): Promise<Arrangement> {
  if (!hand || hand !== arrangeHand(hand)) throw new Error('手札を選び直してください。')
  const { moves, partial } = await math({ op: 'hand', input: hand, count: hand.length })
  if (partial) throw new Error('すべての並びを確認できませんでした。手札を減らしてください。')
  // The search also returns legal 57 and 1729 declarations. Here the
  // challenge asks for a prime, so keep them for feedback only.
  const options = moves.filter((m) => m.prime && !m.text.includes('='))
  if (reverse) options.reverse()
  return { hand, reverse, options }
}

export function inspect(task: Arrangement, action: Action): Play {
  const text = sequence(action.cards ?? [])
  if (action.type !== 'play' || action.factors?.length || canonical(text) !== task.hand)
    throw new Error('式は使わず、手札' + task.hand.length + '枚すべてを出してください。')
  const values = action.jokers ?? []
  if (
    values.length !== text.split('X').length - 1 ||
    values.some((n) => !Number.isInteger(n) || n < 0 || n > 13)
  )
    throw new Error('Xを使うときは値を指定してください。')
  const number = digits(text.replace('X', String(values[0] ?? 0)))
  if (number.startsWith('0')) throw new Error('先頭のXには0を使えません。')
  return { number, text, values, prime: task.options.some((m) => m.number === number) }
}

export function compare(left: string, right: string) {
  if (left === right) return ''
  if (left.length !== right.length)
    return (
      '桁数が違います。' +
      left +
      'は' +
      left.length +
      '桁、' +
      right +
      'は' +
      right.length +
      '桁です。'
    )
  const i = Array.from(left).findIndex((d, pos) => d !== right[pos])
  return '左から' + (i + 1) + '桁目で' + left[i] + 'と' + right[i] + 'に分かれます。'
}

export function rememberOrder({ hand, reverse, options }: Arrangement) {
  const faces = /^[TJQK]+$/.test(hand)
  if (hand.includes('X'))
    return reverse
      ? 'Xで桁を減らせるか考えます。0は先頭以外で、1〜9はどの位置でも1桁になります。'
      : 'Xに10〜13を宣言できると1桁増えます。末尾に置く場合は11や13を候補にしましょう。'
  if (!options.length) {
    const sum = Array.from(digits(hand), Number).reduce((a, b) => a + b, 0)
    if (sum % 3 === 0)
      return 'どの順番でも各桁の和は' + sum + 'で3の倍数です。札を1枚変えてみましょう。'
    if (!/[A379JK]/.test(hand))
      return 'どの札を最後にしても一の位が偶数か5です。2または5で割り切れます。'
    const total = Array.from(hand, (c) => ranks.indexOf(c) + 1).reduce((a, b) => a + b, 0)
    if (faces && total % 11 === 0)
      return (
        '絵札だけなら100を掛けても11で割った余りは変わりません。札の値の和が' +
        total +
        'なのでどの順番でも11の倍数です。'
      )
    if (hand === '49') return '49は7²で、94は偶数です。どちらも素数になりません。'
    return '式や特殊な役も考えると、同じ札を使える場合があります。'
  }
  if (hand === 'JKK') return 'KKJは131311、KJKは131113です。最初の3桁は共通です。'
  if (hand === 'A279') return '1729は標準ルールで革命を起こせます。この問題では素数だけを比べます。'
  if (hand.length === 2 && options.length === 2)
    return 'この2枚はどちらの順に出しても素数です。強い方と弱い方を一緒に覚えましょう。'
  if (faces) return 'T・J・Q・Kはすべて2桁です。左から最初に違う札の大きさで比べられます。'
  if (/[2-9]/.test(hand) && /[TJQK]/.test(hand))
    return '絵札の先頭の桁はすべて1です。2〜9を先頭に置けると、絵札を先頭にしたときより大きくなります。'
  return '同じ札の並べ替えでは各桁の和は変わりません。最後に置ける札を確認し、先頭の数字で強さを比べましょう。'
}

export type Scores = Record<string, { at: number; first: boolean }>
export function scoreKey(hand: string, reverse: boolean) {
  return (reverse ? 'reverse.' : 'normal.') + hand
}

export function recommend(hands: string[], reverse: boolean, scores: Scores, exclude = '') {
  return hands
    .filter((h) => h !== exclude)
    .sort((a, b) => {
      const x = scores[scoreKey(a, reverse)]
      const y = scores[scoreKey(b, reverse)]
      if (!x || !y) return Number(!!x) - Number(!!y)
      return Number(x.first) - Number(y.first) || x.at - y.at
    })[0]
}
