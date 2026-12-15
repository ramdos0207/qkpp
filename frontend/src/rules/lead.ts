import type { Param } from './types'
export const when = {
  always: '場が流れるたび',
  instant: '札を出してすぐに流れたとき',
  passed: 'パスなどで場が流れたとき',
  reversed: '革命中に流れたとき',
  count: '場の札が指定の枚数以上',
  rank: '場に特定の札が含まれる',
}
export const leader = {
  next: '最後に出した人の次の人',
  fewest: '手札が一番少ない人',
  most: '手札が一番多い人',
  seat: '指定した席の人',
  restore: '通常の先手に戻す',
}
export type Lead = {
  when: keyof typeof when
  who: keyof typeof leader
  rank: number
  count: number
  seat: number
  key: string
}
export const leadingRanks = 'A23456789TJQKX'
export function leadText(t: Lead) {
  const condition =
    t.when === 'count'
      ? '場の札が' + t.count + '枚以上'
      : t.when === 'rank'
        ? '場に' + leadingRanks[t.rank - 1] + 'があるとき'
        : when[t.when]
  const person = t.who === 'seat' ? '席' + t.seat : leader[t.who]
  return condition + '　' + person
}

export function leadCode(t: Lead, params: Param[]) {
  if (
    !Object.hasOwn(when, t.when) ||
    !Object.hasOwn(leader, t.who) ||
    typeof t.key !== 'string' ||
    !Number.isInteger(t.rank) ||
    t.rank < 1 ||
    t.rank > 14 ||
    !Number.isInteger(t.count) ||
    t.count < 1 ||
    t.count > 128 ||
    !Number.isInteger(t.seat) ||
    t.seat < 1 ||
    t.seat > 16
  )
    throw new Error('次の場を始める条件と席を確認してください。')
  const code = ['export function lead(): i32 {']
  switch (t.when) {
    case 'instant':
      code.push('  if (!get(28,2)) return 0')
      break
    case 'passed':
      code.push('  if (get(28,2)) return 0')
      break
    case 'reversed':
      code.push('  if (!get(5,0)) return 0')
      break
    case 'count':
      code.push('  if (get(3,0)<' + t.count + ') return 0')
      break
    case 'rank':
      code.push(
        '  let found=false',
        '  for (let k=0;k<get(3,0);k++) {',
        '    if (get(32,k)==' + t.rank + ') found=true',
        '  }',
        '  if (!found) return 0',
      )
      break
  }
  switch (t.who) {
    case 'next':
      code.push('  return get(28,1)')
      break
    case 'restore':
      code.push('  return -1')
      break
    case 'seat':
      if (t.key) {
        code.push('  return param(' + params.length + ')')
        params.push({
          key: t.key,
          description: '流れた後に始める席',
          kind: 'integer',
          min: 1,
          max: 16,
          default: t.seat,
        })
      } else code.push('  return ' + t.seat)
      break
    default:
      code.push(
        '  const size=get(7,0)',
        '  const start=get(28,0)-1',
        '  const dir=get(36,0) ? -1 : 1',
        '  let best=start',
        '  for (let k=1;k<size;k++) {',
        '    const j=(start+size+k*dir)%size',
        '    const status=get(38,j)',
        '    if (status!=0 && status!=-1) continue',
        '    if (get(16,j)' + (t.who === 'most' ? '>' : '<') + 'get(16,best)) best=j',
        '  }',
        '  return best+1',
      )
  }
  return [...code, '}'].join('\n')
}
