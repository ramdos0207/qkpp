import {
  hasRule,
  isClassic,
  isRaw,
  preset,
  type Preset,
  type Settings,
  type SystemRule,
} from '../rules/types'
import { allowedKinds, cardsOnly, penaltyText, replaced, ruleLabel } from './mode'
import {
  closing,
  deck,
  dormantRules,
  extraActions,
  includedRules,
  moduleName,
  ruleChanges,
} from './setup'

/** Only used to pick an initial comparison. The settings themselves are
 * never inferred from the preset name, including explicit empty games. */
export function reference(settings: Settings): Preset {
  if (!settings.systemRules) return settings.preset
  if (isClassic(settings)) return 'classic'
  if (
    hasRule(settings, 'numberKind') &&
    settings.allow.length === 1 &&
    settings.allow[0] === 'semiprime'
  )
    return 'semiprime'
  return settings.preset === 'classic' ? 'standard' : settings.preset
}

export function differences(settings: Settings, id: Preset) {
  const lines = ruleChanges(preset(id), settings).filter((line) => !line.startsWith('ルール　'))
  const dormant = dormantRules(settings)
  for (const mod of settings.modules) {
    if (mod.replaces && dormant.includes(mod.replaces)) continue
    lines.push((mod.replaces ? '差し替え　' : '追加　') + moduleName(mod))
  }
  return lines
}

// The two most visible changes appear beside the table name. The full
// comparison also covers the deck, suspended rules and parameter values.
export function notable(settings: Settings) {
  const usual = preset(reference(settings))
  const used = includedRules(settings)
  const dormant = dormantRules(settings)
  const changes: string[] = []
  function flag(id: SystemRule, on: string, off: string) {
    if (replaced(settings, id) || dormant.includes(id)) return
    if (used.includes(id) !== hasRule(usual, id)) changes.push(used.includes(id) ? on : off)
  }
  if (settings.openHands) changes.push('手札公開')
  for (const m of settings.modules) {
    if (!m.replaces || !dormant.includes(m.replaces)) changes.push(m.name)
  }
  if (isRaw(settings)) changes.push('札の並び')
  flag('sameCount', '同じ枚数', '枚数自由')
  if (isClassic(settings)) {
    flag('classicOrder', '強い組で返す', '強さ自由')
    flag('stairs', '階段あり', '階段なし')
  } else if (!isRaw(settings)) {
    flag('numberOrder', '大きい数で返す', '大小自由')
    if (used.includes('numberKind') && allowedKinds(settings) !== allowedKinds(usual))
      changes.push(allowedKinds(settings))
    flag('numberKind', '数の種類を指定', '数の種類自由')
    if (settings.base !== 10) changes.push(settings.base + '進数')
    flag('factors', '合成数出し', '合成数出しなし')
  }
  flag('draw', 'ドローあり', 'ドローなし')
  flag('dealAll', '全札配り', settings.handSize + '枚配り')
  if (!hasRule(settings, 'dealAll') && settings.handSize !== usual.handSize)
    changes.push(settings.handSize + '枚配り')
  flag('passLock', 'パス後は休み', 'パス後も再参加')
  if (!isRaw(settings)) flag('jokerCut', 'Xで場流し', 'Xで流れない')
  flag('firstWin', '1人上がり', '全員の順位決定')
  flag('give', '1枚渡せる', '渡せない')
  flag('discard', '1枚捨てられる', '捨てられない')
  flag('exchange', '札交換あり', '札交換なし')
  if (hasRule(settings, 'exchange')) flag('exchangeOrder', '数字順に交換', '普通の順に交換')
  if (!cardsOnly(settings)) {
    flag('cut57', '57切り', '57切りなし')
    flag('revolution1729', '1729革命', '1729革命なし')
  }
  if (isClassic(settings)) {
    flag('cut8', '8切り', '8切りなし')
    flag('spade3', '3スペ返し', '3スペ返しなし')
  }
  if (!replaced(settings, 'penalty') && penaltyText(settings) !== penaltyText(usual))
    changes.push('誤宣言で' + penaltyText(settings))
  const pack = deck(settings)
  if (settings.deck !== usual.deck || pack.jokers !== deck(usual).jokers)
    changes.push('1組' + pack.perDeck + '枚')
  return [...new Set(changes)]
}

/** These labels concern the base game. A custom Wasm override is explicitly
 * identified: do not assume it still applies the original condition. */
export function overview(settings: Settings) {
  function effect(id: SystemRule, yes: string, no: string) {
    return ruleLabel(settings, id, yes, no)
  }
  const kind = isRaw(settings)
    ? '好きな札の並び'
    : isClassic(settings)
      ? effect('classicGroups', effect('stairs', '組・階段', '同じ数字の組'), '')
      : settings.base + '進数・' + effect('numberKind', allowedKinds(settings), '種類の制限なし')
  const order = isRaw(settings)
    ? ''
    : isClassic(settings)
      ? effect('classicOrder', '強い組', '強さ自由')
      : effect('numberOrder', '大きい数', '大小自由')
  const extra = extraActions(settings)
  return [
    ['配札', effect('dealAll', '全札配り', settings.handSize + '枚ずつ')],
    ['出す札', kind],
    ['場への返し', [effect('sameCount', '同じ枚数', '枚数自由'), order].filter(Boolean).join('・')],
    [
      '手番',
      effect('draw', '1枚引ける', 'ドローなし') +
        '・' +
        effect('passLock', 'パス後は休み', 'パス後も再参加'),
    ],
    ...(extra ? [['追加操作', extra]] : []),
    ['終局', closing(settings)],
  ]
}
