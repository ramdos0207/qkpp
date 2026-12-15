import {
  activeRules,
  classicRules,
  numberRules,
  isClassic,
  isRaw,
  hasRule,
  preset,
  systemRules,
  withModules,
  type Module,
  type Preset,
  type Settings,
  type SystemRule,
} from './types'

export const ids = Object.keys(systemRules) as SystemRule[]
export const groups = Array.from(new Set(ids.map((id) => systemRules[id].group)))

// Keep the legacy fields in sync for older clients. The full selection
// (including []) is authoritative in the current engine.
function explicit(config: Settings, rules: SystemRule[]) {
  const chosen = ids.filter((id) => rules.includes(id))
  const settings: Settings = {
    ...config,
    systemRules: chosen,
    allow: !chosen.includes('numberKind') && !config.allow.length ? ['prime'] : config.allow,
    factors: chosen.includes('factors'),
    cut57: chosen.includes('cut57'),
    revolution1729: chosen.includes('revolution1729'),
    lockPass: chosen.includes('passLock'),
    firstWin: chosen.includes('firstWin'),
  }
  const keep = settings.modules.filter((m) => !m.replaces || chosen.includes(m.replaces))
  return keep.length === settings.modules.length ? settings : withModules(settings, keep)
}

export function emptyGame() {
  return explicit(preset(), [])
}

// The base preset is a reference for comparisons. Only enabled rules decide
// how plays work. In particular, opening the classic recipe from a blank table
// chooses the one-joker pack and *all* of the individual classic rules.
export function recipe(base: Preset) {
  const settings = preset(base)
  return explicit(settings, activeRules(settings))
}

export function toggle(config: Settings, id: SystemRule, on: boolean) {
  let chosen = activeRules(config).filter((r) => r !== id)
  if (!on && id === 'classicGroups') chosen = chosen.filter((r) => !classicRules.includes(r))
  if (on) {
    if (numberRules.includes(id)) chosen = chosen.filter((r) => !classicRules.includes(r))
    if (classicRules.includes(id)) {
      chosen = chosen.filter((r) => !numberRules.includes(r))
      if (id !== 'classicGroups') chosen.push('classicGroups')
    }
    chosen.push(id)
  }
  return explicit(config, chosen)
}

// An edited system rule keeps the slot of the original. Replacing it again
// does not append a second copy or keep obsolete parameter values.
export function install(config: Settings, m: Module) {
  if (!m.replaces) return withModules(config, [...config.modules, m])
  const base = toggle(config, m.replaces, true)
  const prior = base.modules.findIndex((x) => x.replaces === m.replaces)
  const modules = base.modules.slice()
  if (prior === -1) modules.push(m)
  else modules[prior] = m
  return withModules(base, modules)
}

export function modeLabel(config: Settings) {
  return isClassic(config) ? '大富豪の組' : isRaw(config) ? '札の並び' : config.base + '進数'
}

export function description(config: Settings) {
  return [
    config.modules.some((m) => m.replaces === 'dealAll')
      ? '配札を差し替え'
      : hasRule(config, 'dealAll')
        ? '全札配り'
        : config.handSize + '枚配り',
    modeLabel(config),
    hasRule(config, 'draw') ? 'ドローあり' : 'ドローなし',
    hasRule(config, 'sameCount') ? '同じ枚数で返す' : '枚数自由',
  ].join(' / ')
}

export function conflicts(config: Settings) {
  const result: string[] = []
  const has = (id: SystemRule) => hasRule(config, id)
  if (has('exchangeOrder') && !has('exchange'))
    result.push('交換の強さを使うには「前局の順位で札を交換」を追加してください。')
  if (has('jokerCut') && has('spade3'))
    result.push('Xで直ちに場が流れるので、スペードの3で返す機会がありません。')
  if (
    has('dealAll') &&
    !config.modules.some((m) => m.replaces === 'dealAll') &&
    has('draw') &&
    (!has('refill') || config.refill === 'none')
  )
    result.push('配り切った後の山札が空です。ドローを使うには、捨て札で山札を補充してください。')
  if (has('refill') && config.refill === 'none')
    result.push('捨て札を使うには、ルールの詳細で補充方法を選んでください。')
  if (isClassic(config) && numberRules.some(has))
    result.push('同じ数字の組があるため、数に関するルールは適用されません。')
  if (!isClassic(config) && classicRules.some(has))
    result.push('普通の大富豪のルールを使うには「同じ数字の組」を追加してください。')
  if (
    (has('revolution1729') && !isClassic(config) && !has('numberOrder')) ||
    (has('classicRevolution') && isClassic(config) && !has('classicOrder'))
  )
    result.push('革命は起きますが、大小の比較がないので返せる札は変わりません。')
  return result
}

export function policyText(id: SystemRule, value: number) {
  switch (id) {
    case 'dealAll':
      return value === 0 ? '全員に配り切る' : value + '枚ずつ配る'
    case 'diamondStart':
      return '席' + (value + 1) + 'から開始（通常の先手は席1、ダイヤの3は席2）'
    case 'exchange':
      return '1位と最下位が交換する札は' + value + '枚'
    case 'draw':
      return value ? '手番の最初にドローできる' : '手番の最初にドローできない'
    case 'refill':
      return ['補充しない', '古い順に補充', 'シャッフルして補充'][value]
    case 'passLock':
      return value ? 'パスしたら場が流れるまで休み' : 'パスの次の手番でも出せる'
    case 'firstWin':
      return '1人目の上がりで' + (value ? '終局する' : '続行する（ほかに2人以上いるとき）')
    case 'exchangeOrder':
      return '交換時の2の強さは' + value + '（大きいほど強い）'
    case 'give':
      return value ? '席' + value + 'に1枚渡せる' : 'この局面では渡せない'
    case 'discard':
      return value ? '1枚捨てられる' : 'この局面では捨てられない'
    case 'penalty':
      return 'この宣言が誤りなら' + value + '枚引く'
    default:
      return ''
  }
}
