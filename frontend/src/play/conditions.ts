import { cardList, hasRule, type Settings, type View } from '../rules/types'
import { ranks } from './draft'
import { cardsOnly, opening, response } from './mode'
import { builtinName, parameter, ruleValue } from './setup'
import { mark, matchesMask, temporaryLimits } from './temporary'

function matchOne(card: string | undefined, numbers: boolean) {
  if (!card || card === 'X') return '好きな札を1枚'
  const rank = numbers ? ranks.indexOf(card[0]) : card[0]
  return rank + 'か' + mark(card, false) + 'の札を1枚。Xも可'
}

function suitPattern(cfg: Settings, cards: string[]) {
  const mode = ruleValue(cfg, 'suitMatch')
  const wild = !!ruleValue(cfg, 'suitWild')
  const needs = (mode === 0 ? cards.slice(0, 1) : cards).map((c) => mark(c, mode === 2))
  return { mode, wild, needs }
}

function suitsToMatch(cfg: Settings, cards: string[], count: string) {
  const { mode, wild, needs } = suitPattern(cfg, cards)
  if (!wild && needs.includes('')) return '場のXに合うスートがありません'
  const pattern = needs.map((s) => s || '任意').join('・')
  const short = pattern.length > 14 ? (mode === 2 ? '同じ色の順' : '同じスートの順') : pattern
  return count + '　' + (mode === 0 ? '先頭は' : '') + short + (wild ? '（X可）' : '')
}

function parameterText(cfg: Settings, key: string) {
  const spec = cfg.modules.flatMap((m) => m.params).find((p) => p.key === key)
  return spec ? parameter(cfg, spec) || '' : ''
}

function sequence(cfg: Settings) {
  return cardList(parameterText(cfg, 'cutSequence'))
    .map((rank) => ranks[rank])
    .join('')
}

// Use public field and rule parameters only. In particular, a user-selected
// module name is not proof of its behaviour, and no custom Wasm runs here.
export function fieldHint(cfg: Settings, view: View, smart: boolean, numbers: boolean) {
  const { field, revolution } = view
  const base = field ? response(cfg, field, revolution, smart) : opening(cfg)
  if (!cfg.modules.length) return base
  const rules = cfg.modules.map(builtinName)
  if (rules.includes(undefined)) {
    const custom = cfg.modules.some((m) => m.replaces) ? 'ルールの差し替えあり' : '追加ルールあり'
    return (smart && field ? '場に' + field.cards.length + '枚　' : '') + custom
  }
  const limits = temporaryLimits(cfg, view, rules, numbers)
  if (limits.length) {
    const restriction = limits.map((c) => c.label).join('　')
    if (restriction.length + base.length <= 32) return base + '　' + restriction
    return (smart && field ? '場に' + field.cards.length + '枚　' : '') + restriction
  }
  if (rules.includes('同じ数字かスートで返す')) return matchOne(field?.cards[0], numbers)
  if (field) {
    const count = smart ? field.cards.length + '枚' : '同じ枚数'
    if (rules.includes('スートをそろえて返す')) {
      const pattern = suitsToMatch(cfg, field.cards, count)
      if (!rules.includes('小さい数で返す') && !cardsOnly(cfg) && hasRule(cfg, 'numberOrder')) {
        if (field.value === 'X') return base
        return pattern + '　' + (revolution ? '小さい数' : '大きい数')
      }
      return pattern
    }
    if (rules.includes('小さい数で返す')) return count + 'で、場より小さい素数'
  }
  const extra = shortRule(cfg, rules)
  if (!extra) return base
  if (!field || base.length + extra.length > 32)
    return (smart && field ? '場に' + field.cards.length + '枚　' : '') + extra
  return base + '　' + extra
}

function shortRule(cfg: Settings, rules: (string | undefined)[]) {
  if (rules.includes('次の人が2枚引く') && ruleValue(cfg, 'drawTrigger')) {
    const trigger = parameterText(cfg, 'drawTrigger')
    if (trigger.length <= 9)
      return trigger + 'を含むと追加ドロー' + ruleValue(cfg, 'drawAmount') + '枚'
  }
  if (rules.includes('双子素数縛り')) return '双子素数のみ'
  if (rules.includes('回文縛り')) return '10進数で回文のみ'
  if (rules.includes('素数の桁数制限')) return '素数は' + ruleValue(cfg, 'primeDigits') + '桁まで'
  if (rules.includes('出す枚数の上限'))
    return '場に出せるのは' + ruleValue(cfg, 'maxCards') + '枚まで'
  if (rules.includes('倍数で特殊役')) return ruleValue(cfg, 'specialDivisor') + 'の倍数は特殊役'
  if (rules.includes('指定した並びで場流し')) {
    const target = sequence(cfg)
    if (target.length && target.length <= 8) return target + 'で場流し'
  }
  if (rules.includes('末尾で場を流す') && ruleValue(cfg, 'ends')) {
    const ends = parameterText(cfg, 'ends')
    if (ends.length <= 9) return '末尾が' + ends + 'で場流し'
  }
  if (rules.includes('偶数枚で逆回り')) return '偶数枚で逆回り'
  return ''
}

// Explain simple, visible constraints as cards are selected. Remain advisory:
// execution order and the official decision belong to the rule engine.
export function selectionHint(
  cfg: Settings,
  view: View,
  cards: string[],
  text: string,
  used = cards.length,
  numbers = false,
) {
  if (!cfg.modules.length || !cards.length) return ''
  const rules = cfg.modules.map(builtinName)
  if (rules.includes(undefined)) return ''
  const limit = temporaryLimits(cfg, view, rules, numbers).find((c) => c.rejects(cards, used))
  if (limit) return 'この手は' + limit.label
  const field = view.field?.cards
  if (rules.includes('同じ数字かスートで返す')) {
    if (cards.length !== 1 || text.includes('=')) return '1枚だけ選びます'
    const c = cards[0],
      other = field?.[0]
    if (other && c !== 'X' && other !== 'X' && c[0] !== other[0] && c[1] !== other[1])
      return '場と数字かスートを合わせます'
  }
  if (field && rules.includes('スートをそろえて返す')) {
    const { mode, wild, needs } = suitPattern(cfg, field)
    for (let i = 0; i < needs.length && i < cards.length; i++) {
      const actual = mark(cards[i], mode === 2)
      if (wild && (!needs[i] || !actual)) continue
      if (!needs[i]) return '場のXに合うスートがありません'
      if (actual !== needs[i]) return i + 1 + '枚目を' + needs[i] + 'に合わせます'
    }
    if (cards.length !== field.length) return '場と同じ枚数で返します'
  }
  if (rules.includes('出す枚数の上限') && cards.length > ruleValue(cfg, 'maxCards')) {
    return '場に出せるのは' + ruleValue(cfg, 'maxCards') + '枚まで'
  }
  if (
    rules.includes('連続ジョーカー制限') &&
    text === 'X' &&
    (view.singleJokers ?? 0) >= ruleValue(cfg, 'singleX')
  )
    return 'Xの1枚出しは上限です'
  if (rules.includes('素数の桁数制限') && text !== 'X' && !cardsOnly(cfg)) {
    const digits = text.split('=')[0].length
    const limit = ruleValue(cfg, 'primeDigits')
    if (digits > limit) return '選択中は' + digits + '桁。素数は' + limit + '桁まで'
  }
  const triggered = (effects: string) =>
    effects && effects !== 'なし' ? '成功すれば' + effects : ''
  if (rules.includes('次の人が2枚引く') && matchesMask(cards, ruleValue(cfg, 'drawTrigger'))) {
    const target = parameterText(cfg, 'drawSeat')
    if (
      ruleValue(cfg, 'drawSeat') === 2 &&
      (!view.field ||
        view.field.seat === view.turn ||
        view.rank.includes(view.field.seat) ||
        view.left.includes(view.field.seat))
    ) {
      return '追加ドローの対象がいません'
    }
    const requested = ruleValue(cfg, 'drawAmount')
    if (!view.remaining) return '山札が空のため追加ドローはありません'
    const count = Math.min(view.remaining, requested)
    return triggered(
      target + 'に追加ドロー' + count + '枚' + (count < requested ? '（山札不足）' : ''),
    )
  }
  if (rules.includes('札を選んで特殊効果')) {
    const choices = ruleValue(cfg, 'effectCards')
    const matches = cards.map((card) => !!(choices & (1 << (ranks.indexOf(card[0]) - 1))))
    if (
      [matches.some(Boolean), matches[0], matches.at(-1), matches.every(Boolean)][
        ruleValue(cfg, 'effectAt')
      ]
    ) {
      return triggered(parameterText(cfg, 'effectFlags'))
    }
  }
  if (
    rules.includes('末尾で場を流す') &&
    ruleValue(cfg, 'ends') & (1 << (ranks.indexOf(cards.at(-1)![0]) - 1))
  )
    return triggered('場流し')
  if (rules.includes('指定した並びで場流し') && sequence(cfg) === cards.map((c) => c[0]).join(''))
    return triggered('場流し')
  if (rules.includes('偶数枚で逆回り') && cards.length % 2 === 0) return triggered('逆回り')
  return ''
}
