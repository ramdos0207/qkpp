import { derived, get, readable, writable } from 'svelte/store'
import { cached, go, me, remember, toast } from '../app'
import { digits, ranks } from '../numbers/notation'
import { practiceToken } from '../numbers/practice'

export type Goal = { id: string; name: string; items: string[] }
const owner = (uid: string) => 'goals.v1.' + (uid || 'guest')
const revision = writable(0)
const foreign = readable(0, (set) => {
  function refresh(e: StorageEvent) {
    if (!e.key || e.key.startsWith('qk.goals.v1.')) set(Date.now())
  }
  window.addEventListener('storage', refresh)
  return () => window.removeEventListener('storage', refresh)
})
function read(id: string): Goal[] {
  const raw = cached<Goal[]>(owner(id), [])
  if (!Array.isArray(raw)) return []
  return raw
    .filter(
      (g) =>
        g && /^[a-zA-Z0-9-]+$/.test(g.id) && typeof g.name === 'string' && Array.isArray(g.items),
    )
    .slice(0, 16)
    .map((g) => ({
      ...g,
      items: g.items
        .filter((t) => typeof t === 'string' && t && practiceToken(t) === t)
        .slice(0, 200),
    }))
}

export const goals = derived([me, revision, foreign], ([$me]) => read($me.id))
export function latest(id: string) {
  return cached(owner(id) + '.last', '')
}

// Prefer the fewest ranks that spell this exact decimal value. '110'
// needs A,T even though the first two digits could look like a J.
export function shortToken(value: string, atLeast = 1) {
  if (!/^[1-9][0-9]{0,15}$/.test(value) || value === '1') return ''
  const tokens: Array<Map<number, string>> = Array.from(
    { length: value.length + 1 },
    () => new Map(),
  )
  tokens[0].set(0, '')
  for (let i = 0; i < value.length; i++) {
    if (value[i] === '0') continue
    for (const [n, prior] of tokens[i]) {
      for (const width of [2, 1]) {
        const next = i + width
        if (next > value.length) continue
        const v = Number(value.slice(i, next))
        if (v <= 13) tokens[next].set(n + 1, prior + ranks[v - 1])
      }
    }
  }
  return (
    [...tokens[value.length]].filter(([n]) => n >= atLeast).sort((a, b) => a[0] - b[0])[0]?.[1] ??
    practiceToken(value)
  )
}
export function manualToken(text: string) {
  const word = text.normalize('NFKC').toUpperCase().replaceAll('・', '').replaceAll('·', '')
  return /^[0-9]+$/.test(word) ? shortToken(word) : practiceToken(word)
}
export function saveGoal(
  id: string,
  title: string,
  items: string[],
  op: 'add' | 'remove' | 'name' | 'delete' = 'add',
) {
  const uid = get(me).id
  const old = read(uid)
  const existing = old.find((g) => g.id === id)
  if (id && !existing) throw new Error('このリストは別のタブで削除されました。選び直してください。')
  const name = (!id || op === 'name' ? title : existing?.name)?.trim()
  if (!name || name.length > 32) throw new Error('リスト名を1〜32文字で入力してください。')
  if (old.some((g) => g.id !== id && g.name === name))
    throw new Error('同じ名前のリストがあります。別の名前を付けてください。')
  if (!existing && old.length >= 16)
    throw new Error('リストは16件までです。使わないリストを削除してください。')
  const selected = new Set(items)
  if (items.some((token) => !token || practiceToken(token) !== token))
    throw new Error('2以上16桁以内の数、または札の並びを指定してください。')
  const before = existing?.items ?? []
  const next =
    op === 'add'
      ? [...new Set([...before, ...items])]
      : op === 'remove'
        ? before.filter((t) => !selected.has(t))
        : before
  if (next.length > 200)
    throw new Error('1リストに200件までです。数を絞り込むか、別のリストを選んでください。')
  const item = {
    id:
      id || Array.from(crypto.getRandomValues(new Uint32Array(3)), (n) => n.toString(16)).join('-'),
    name,
    items: next,
  }
  const rest = old.filter((g) => g.id !== id)
  if (!remember(owner(uid), op === 'delete' ? rest : [item, ...rest]))
    throw new Error('リストを保存できませんでした。端末の空き容量を確認してください。')
  if (op !== 'delete') remember(owner(uid) + '.last', item.id)
  revision.update((n) => n + 1)
  return { id: item.id, name, added: next.length - before.length }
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
export function drill(name: string, items: string[], mix = true) {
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
export function takeGoal() {
  const value = pending
  pending = undefined
  return value?.owner === get(me).id ? value : undefined
}
