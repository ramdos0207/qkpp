import {
  cardList,
  hasRule,
  modified,
  presetLabel,
  presets,
  systemRules,
  type Module,
  type Param,
  type Preset,
  type Settings,
} from '../rules/types'
import { differences, overview, reference } from './guide'
import { penaltyText, ruleLabel } from './mode'
import {
  builtinRule,
  deck,
  dormantRules,
  exchangeLabel,
  includedRules,
  moduleName,
  openHandsNotice,
  parameter,
  ruleDescription,
  ruleValue,
  usesDeck,
} from './setup'

// A rule name may be typed or imported. Only include it by request and
// exclude links, handles, long identifiers and control characters.
function displayName(name: string) {
  const text = name.normalize('NFKC').trim()
  if (!/^[\p{L}\p{N}\p{M} ・、〜~()「」『』+×!?≠=♠♥♦♣-]{1,64}$/u.test(text)) return ''
  if (/[a-z0-9]{16,}/i.test(text.replace(/[ -]/g, ''))) return ''
  return text
}

const faces = 'A23456789TJQKX'
function composition(settings: Settings) {
  const cards = cardList(settings.deck)
  const counts = Array<number>(13).fill(0)
  for (const rank of cards) if (rank <= 13) counts[rank - 1]++
  const groups: string[] = []
  for (let i = 0; i < counts.length; i++) {
    if (!counts[i]) continue
    const start = i
    while (counts[i + 1] === counts[start]) i++
    const label = start === i ? faces[i] + 'を' : faces[start] + '〜' + faces[i] + '各'
    groups.push(label + counts[i] + '枚')
  }
  const pack = deck(settings)
  if (pack.jokers) groups.push('Xを' + pack.jokers + '枚')
  return '1組' + pack.perDeck + '枚　' + groups.join('、')
}

function settingValue(settings: Settings, param: Param, trusted: boolean) {
  if (param.kind === 'list') {
    const cards = cardList(parameter(settings, param) ?? '')
    return cards.map((n) => faces[n - 1]).join(' ') || 'なし'
  }
  // Choices, like labels, can be arbitrary descriptions. Only use the
  // packaged labels, otherwise identify each selected option by number.
  if (!trusted && (param.kind === 'choice' || param.kind === 'multiple')) {
    const n = ruleValue(settings, param.key)
    if (!Number.isSafeInteger(n)) return '未設定'
    if (param.kind === 'choice') return '選択肢' + (n + 1)
    return (
      param.options?.flatMap((_, i) => (n & (1 << i) ? ['選択肢' + (i + 1)] : [])).join('・') ||
      'なし'
    )
  }
  return parameter(settings, param) ?? '未設定'
}

function describe(settings: Settings, mod: Module, i: number) {
  const trusted = builtinRule(mod)
  const lines = [i + 1 + '. ' + moduleName(mod)]
  const summary = ruleDescription(mod)
  if (summary) lines.push('　' + summary)
  for (const [j, p] of mod.params.entries()) {
    const label = trusted?.labels[j] || '設定' + (j + 1)
    lines.push('　' + label + '　' + settingValue(settings, p, !!trusted))
  }
  return lines
}

/** A readable rule sheet, built from a narrow set of display values.
 * Never serialize the settings object, the surrounding room or editor. */
export function ruleSheet(
  settings: Settings,
  short = false,
  names = false,
  against: Preset = reference(settings),
) {
  let hidden = 0
  let custom = 0
  const modules = settings.modules.map((mod, i) => {
    const official = builtinRule(mod)?.name
    if (official === mod.name) return mod
    custom++
    const name = names && displayName(mod.name)
    if (!name) hidden++
    return { ...mod, name: name || official || '自作ルール' + (i + 1) }
  })
  const cfg = { ...settings, modules }
  const included = includedRules(cfg)
  const dormant = dormantRules(cfg)
  const changes = differences(cfg, against)
  const penalty = penaltyText(cfg)
  const specials = included
    .filter((id) =>
      ['cut57', 'revolution1729', 'jokerCut', 'spade3', 'cut8', 'classicRevolution'].includes(id),
    )
    .map((id) => systemRules[id].name)
  const title =
    presetLabel(cfg) + (cfg.systemRules ? '' : modified(cfg) ? '（変更あり）' : '（公式）')
  const lines = [
    'QK++　' + title,
    '',
    '【遊び方】',
    ...overview(cfg).map(([label, value]) => label + '　' + value),
    ...(specials.length ? ['特殊役　' + specials.join('・')] : []),
    '誤宣言　' +
      (penalty.endsWith('枚') || penalty === '出した枚数' ? penalty + 'を引く' : penalty),
    '手札公開　' + (cfg.openHands ? openHandsNotice(cfg) : 'なし'),
    '',
    '【公式「' + presets[against] + '」との違い】',
    ...(changes.length
      ? changes.map((line) => '・' + line)
      : ['基本ルールと設定値に違いはありません。']),
  ]
  if (!short) {
    lines.push('', '【使用する基本ルール】')
    if (!included.length) lines.push('なし')
    for (const id of included) {
      const rule = systemRules[id]
      lines.push('・' + rule.name + '　' + rule.description)
    }
    if (dormant.length)
      lines.push(
        'この組み合わせでは使わないルール　' + dormant.map((id) => systemRules[id].name).join('・'),
      )
    if (modules.length) {
      lines.push(
        '',
        '【差し替え・追加ルール】',
        '基本ルールを差し替えてから、追加ルールを上から順に適用します。',
      )
      for (const [i, mod] of modules.entries()) {
        if (mod.replaces && dormant.includes(mod.replaces)) {
          lines.push(i + 1 + '. ' + moduleName(mod) + '（この組み合わせでは無効）')
        } else lines.push(...describe(cfg, mod, i))
      }
    }
    lines.push(
      '',
      '【使用する札】',
      'デッキ数　' + (cfg.decks ? cfg.decks + '組' : '人数に応じて自動調整'),
      composition(cfg),
    )
    if (usesDeck(cfg)) {
      const refill = { fifo: '古い順', shuffle: 'シャッフル', none: 'なし' }
      lines.push('山札の補充　' + ruleLabel(cfg, 'refill', refill[cfg.refill], 'なし'))
    }
    if (hasRule(cfg, 'exchange')) lines.push('再戦時の交換　' + exchangeLabel(cfg))
  }
  return { text: lines.join('\n'), custom, hidden }
}
