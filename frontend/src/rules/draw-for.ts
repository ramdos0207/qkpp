import type { Param } from './types'
import type { Term } from './conditions'

export const recipients = {
  next: '進行方向の隣の人',
  previous: '反対方向の隣の人',
  lowest: '手札が一番少ない人',
  highest: '手札が一番多い人',
  last: '直前に出した人',
  field: '場に出した人',
  cancel: '前のルールの指定を解除',
}
export interface Extra {
  who: keyof typeof recipients
  amount: number
  key: string
  any: boolean
  terms: Term[]
}

export function recipientText(extra: Extra) {
  return recipients[extra.who] + (extra.who === 'cancel' ? '' : 'が' + extra.amount + '枚引く')
}

// An independent effect evaluates against the final, accepted declaration.
// It never changes the verdict or sees the contents of anybody's hand.
export function effectCode(effect: Extra, params: Param[], test: (term: Term) => string) {
  const { who, amount, key, terms } = effect
  if (
    !Object.hasOwn(recipients, who) ||
    !Array.isArray(terms) ||
    terms.length > 4 ||
    typeof key !== 'string' ||
    !Number.isInteger(amount) ||
    amount < 1 ||
    amount > 4
  )
    throw new Error('追加ドローは1〜4枚、条件は4件まで指定できます。')
  const lines = ['export function drawFor(): i32 {']
  const condition = terms.map(test).join(effect.any ? ' || ' : ' && ')
  if (condition) lines.push('  if (!(' + condition + ')) return 0')
  if (who === 'cancel') return [...lines, '  return -1', '}'].join('\n')
  let value = String(amount)
  if (key) {
    value = 'param(' + params.length + ')'
    params.push({
      key,
      kind: 'integer',
      min: 1,
      max: 4,
      default: amount,
      description: '追加ドローの枚数',
    })
  }
  lines.push('  let actor=get(6,0)')
  if (who === 'last' || who === 'field') {
    lines.push(
      '  let seat=get(' + (who === 'last' ? 49 : 35) + ',0)-1',
      '  if (seat<0 || seat==actor || (get(38,seat)!=0 && get(38,seat)!=-1)) return 0',
    )
  } else {
    const forward = who !== 'previous'
    const adjacent = who === 'next' || who === 'previous'
    lines.push(
      '  let size=get(7,0)',
      '  let dir=(get(36,0) ^ ((get(25,0)>>10)&1))!=0 ? ' + (forward ? '-1:1' : '1:-1'),
      '  let seat=-1',
      '  for (let i=1; i<size; i++) {',
      '    let j=(actor+size+i*dir)%size',
      '    if (get(38,j)!=0 && get(38,j)!=-1) continue',
      adjacent
        ? '    seat=j; break'
        : '    if (seat<0 || get(16,j)' + (who === 'lowest' ? '<' : '>') + 'get(16,seat)) seat=j',
      '  }',
      '  if (seat<0) return 0',
    )
  }
  lines.push('  return ((seat+1)<<8) | ' + value, '}')
  return lines.join('\n')
}
