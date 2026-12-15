import {
  hasRule,
  isClassic,
  isRaw,
  type Field,
  type Settings,
  type SystemRule,
} from '../rules/types'

export function replaced(settings: Settings, id: SystemRule) {
  return settings.modules.some((module) => module.replaces === id)
}

export function ruleLabel(settings: Settings, id: SystemRule, yes = 'あり', no = 'なし') {
  return replaced(settings, id) ? '差し替えあり' : hasRule(settings, id) ? yes : no
}

// A raw arrangement and a classic group both use card symbols. Neither is a
// number: in particular a joker needs no declaration and field.value must not
// be passed to BigInt. Only classic groups use the 3…K, A, 2 hand order.
export function cardsOnly(settings: Settings) {
  return isClassic(settings) || isRaw(settings)
}

export function allowedKinds(settings: Settings) {
  if (replaced(settings, 'numberKind')) return '差し替えあり'
  return hasRule(settings, 'numberKind')
    ? settings.allow
        .map((k) => ({ prime: '素数', semiprime: '半素数', composite: '合成数' })[k])
        .join('・')
    : '種類の制限なし'
}

export function opening(settings: Settings) {
  if (isRaw(settings)) return '好きな並びで出せます'
  if (isClassic(settings))
    return hasRule(settings, 'stairs') ? '組か階段を出せます' : '同じ数字の組を出せます'
  return hasRule(settings, 'numberKind')
    ? allowedKinds(settings) + 'を出せます'
    : '好きな数を出せます'
}

export function response(settings: Settings, field: Field, revolution: boolean, smart: boolean) {
  const count = hasRule(settings, 'sameCount')
  const prefix = count ? (smart ? field.cards.length + '枚で' : '同じ枚数で') : ''
  if (isClassic(settings)) {
    if (field.value === 'X' && hasRule(settings, 'spade3')) return 'スペードの3で場流し'
    const kind = field.stair ? '階段' : '同じ数字の組'
    return (
      prefix + (prefix ? '、' : '') + (hasRule(settings, 'classicOrder') ? 'より強い' : '') + kind
    )
  }
  if (hasRule(settings, 'numberOrder')) {
    if (field.value === 'X')
      return hasRule(settings, 'jokerCut')
        ? 'もう1枚のXで場流し'
        : 'Xには返せません。パスしてください。'
    return prefix + (prefix ? '、' : '') + 'これより' + (revolution ? '小さい' : '大きい') + '数'
  }
  if (!count) return opening(settings)
  return prefix + (isRaw(settings) ? '好きな並び' : '数を作ります')
}

export function penaltyText(settings: Settings) {
  if (replaced(settings, 'penalty')) return '差し替えあり'
  if (!hasRule(settings, 'penalty') || !settings.penalty) return '手番を消費'
  return settings.penalty < 0 ? '出した枚数' : settings.penalty + '枚'
}
