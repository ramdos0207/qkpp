import { get } from 'svelte/store'
import { go, me, toast } from '../app'
import { digits, ranks } from './notation'
import { practiceToken } from './practice'

// Prefer the fewest ranks that spell this exact decimal value. '110'
// needs A,T even though the first two digits could look like a J.
export function shortToken(value: string) {
  if (!/^[1-9][0-9]{0,15}$/.test(value) || value === '1') return ''
  const shortest: string[] = ['']
  for (let i = 0; i < value.length; i++) {
    if (shortest[i] === undefined || value[i] === '0') continue
    for (const width of [1, 2]) {
      const next = i + width
      if (next > value.length) continue
      const rank = Number(value.slice(i, next))
      if (rank > 13) continue
      const token = shortest[i] + ranks[rank - 1]
      if (!shortest[next] || token.length <= shortest[next].length) shortest[next] = token
    }
  }
  return shortest[value.length] ?? practiceToken(value)
}

function similar(token: string, skip: Set<string>) {
  const len = token.length
  const choices: string[][] = [[], [], []]
  const decimal = token.includes('0')
  const alphabet = decimal ? '0123456789' : ranks.slice(0, -1)
  for (let k = 0; k < len; k++)
    for (const rank of alphabet) {
      if (rank === token[k] || (decimal && !k && rank === '0')) continue
      const t = token.slice(0, k) + rank + token.slice(k + 1)
      const value = digits(t)
      if (value.length !== digits(token).length || value === '1' || skip.has(value)) continue
      const number = BigInt(value)
      const hard = [7n, 11n, 13n, 17n, 19n].some((f) => number !== f && number % f === 0n)
      const easy = [2n, 3n, 5n].some((f) => number !== f && number % f === 0n)
      choices[hard && !easy ? 0 : easy ? 2 : 1].push(t)
    }
  const pool = choices.find((row) => row.length)
  return pool?.[Math.floor(Math.random() * pool.length)]
}
type DrillList = { owner: string; list: string[]; name: string; about: string }
let pending: DrillList | undefined
export function startDrill(name: string, items: string[], mix = true) {
  const base = [...new Set(items.filter((t) => t && practiceToken(t) === t))].slice(0, 200)
  if (!base.length) {
    toast('練習できる数がありません。2〜16桁の範囲など、条件を変えてください。', true)
    return
  }
  const skip = new Set(base.map(digits))
  const list = base.slice()
  if (mix)
    for (const token of base) {
      const t = similar(token, skip)
      if (t) {
        skip.add(digits(t))
        list.push(practiceToken(t))
      }
    }
  pending = {
    owner: get(me).id,
    list,
    name: '図鑑から練習',
    about:
      name +
      'の' +
      base.length +
      '件' +
      (list.length > base.length
        ? 'と、1か所だけ変えた' + (list.length - base.length) + '件'
        : '') +
      'を練習します。',
  }
  go('/learn/drill/book')
}
export function takeDrillRange() {
  const value = pending
  pending = undefined
  return value?.owner === get(me).id ? value : undefined
}
