import { hasRule, isClassic, type Field, type Settings, type PresetFeature } from '../rules/types'

export function ruleLabel(settings: Settings, id: PresetFeature, yes = 'あり', no = 'なし') {
  return hasRule(settings, id) ? yes : no
}

export function cardsOnly(settings: Settings) {
  return isClassic(settings)
}

export function allowedKinds(settings: Settings) {
  if (!settings.allow.length) return '合成数（素因数分解の式が必要）'
  return hasRule(settings, 'numberKind')
    ? settings.allow
        .map((k) => ({ prime: '素数', semiprime: '半素数', composite: '合成数' })[k])
        .join('・')
    : '種類の制限なし'
}

export function opening(settings: Settings) {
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
    if (field.value === 'X' && hasRule(settings, 'spade3')) return 'スペードの3で場を流す'
    const kind = field.stair ? '階段' : '同じ数字の組'
    return (
      prefix + (prefix ? '、' : '') + (hasRule(settings, 'classicOrder') ? 'より強い' : '') + kind
    )
  }
  if (hasRule(settings, 'numberOrder')) {
    if (field.value === 'X')
      return hasRule(settings, 'jokerCut')
        ? 'もう1枚のXで場を流す'
        : 'Xには返せません。パスしてください。'
    return prefix + (prefix ? '、' : '') + 'これより' + (revolution ? '小さい' : '大きい') + '数'
  }
  if (!count) return opening(settings)
  return prefix + '数を作ります'
}

export function penaltyText(settings: Settings) {
  if (!hasRule(settings, 'penalty') || !settings.penalty) return '手番を消費'
  return settings.penalty < 0 ? '出した枚数' : settings.penalty + '枚'
}
