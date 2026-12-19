import {
  featureDescriptions,
  hasRule,
  isClassic,
  openHandsLabel,
  preset,
  type Preset,
  type Settings,
  type PresetFeature,
} from '../rules/types'
import { allowedKinds, cardsOnly, penaltyText, ruleLabel } from './mode'
import { closing, deck, includedRules, ruleChanges } from './setup'

export function reference(settings: Settings): Preset {
  return settings.preset
}

export function differences(settings: Settings, id: Preset) {
  const lines = ruleChanges(preset(id), settings).filter((line) => !line.startsWith('ルール　'))
  return lines
}

// The two most visible changes appear beside the table name. The full
// comparison also covers the deck, suspended rules and parameter values.
export function notable(settings: Settings) {
  const usual = preset(reference(settings))
  const used = includedRules(settings)
  const changes: string[] = []
  function flag(id: PresetFeature, on: string, off: string) {
    if (used.includes(id) !== hasRule(usual, id)) changes.push(used.includes(id) ? on : off)
  }
  function special(id: PresetFeature) {
    const name = featureDescriptions[id].name
    flag(id, name, name + 'なし')
  }
  if (settings.openHands) changes.push(openHandsLabel)
  flag('sameCount', '同じ枚数', '枚数自由')
  if (isClassic(settings)) {
    flag('classicOrder', '強い組で返す', '強さ自由')
    flag('stairs', '階段あり', '階段なし')
  } else {
    flag('numberOrder', '大きい数で返す', '大小自由')
    if (used.includes('numberKind') && allowedKinds(settings) !== allowedKinds(usual))
      changes.push(allowedKinds(settings))
    flag('numberKind', '数の種類を指定', '数の種類自由')
    if (settings.base !== 10) changes.push(settings.base + '進数')
    flag('factors', '合成数出し', '合成数出しなし')
  }
  flag('draw', 'ドローあり', 'ドローなし')
  flag('dealAll', featureDescriptions.dealAll.name, settings.handSize + '枚配り')
  if (!hasRule(settings, 'dealAll') && settings.handSize !== usual.handSize)
    changes.push(settings.handSize + '枚配り')
  flag('passLock', 'パス後は休み', 'パス後も再参加')
  flag('jokerCut', 'Xの1枚出しで場を流す', 'Xの1枚出しで場が流れない')
  if (!cardsOnly(settings)) {
    special('cut57')
    special('revolution1729')
  }
  if (isClassic(settings)) {
    special('cut8')
    special('spade3')
  }
  if (penaltyText(settings) !== penaltyText(usual)) changes.push('誤宣言で' + penaltyText(settings))
  const pack = deck(settings)
  if (settings.deck !== usual.deck || pack.jokers !== deck(usual).jokers)
    changes.push('1組' + pack.perDeck + '枚')
  return [...new Set(changes)]
}

export function replyRule(settings: Settings) {
  const order = isClassic(settings)
    ? ruleLabel(settings, 'classicOrder', '強い組', '強さ自由')
    : ruleLabel(settings, 'numberOrder', '大きい数', '大小自由')
  return [ruleLabel(settings, 'sameCount', '同じ枚数', '枚数自由'), order]
    .filter(Boolean)
    .join('・')
}

export function overview(settings: Settings) {
  function effect(id: PresetFeature, yes: string, no: string) {
    return ruleLabel(settings, id, yes, no)
  }
  const kind = isClassic(settings)
    ? effect('classicGroups', effect('stairs', '組・階段', '同じ数字の組'), '')
    : settings.base + '進数・' + effect('numberKind', allowedKinds(settings), '種類の制限なし')
  return [
    ['配札', effect('dealAll', featureDescriptions.dealAll.name, settings.handSize + '枚ずつ')],
    ['出す札', kind],
    ['場への返し', replyRule(settings)],
    [
      '手番',
      effect('draw', '1枚引ける', 'ドローなし') +
        '・' +
        effect('passLock', 'パス後は休み', 'パス後も再参加'),
    ],
    ['終局', closing(settings)],
  ]
}
