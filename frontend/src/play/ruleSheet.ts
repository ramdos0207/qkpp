import {
  cardList,
  hasRule,
  modified,
  presetLabel,
  presets,
  featureDescriptions,
  openHandsLabel,
  type Preset,
  type Settings,
} from '../rules/types'
import { differences, overview, reference } from './guide'
import { penaltyText, ruleLabel } from './mode'
import { deck, exchangeLabel, includedRules, openHandsNotice, usesDeck } from './setup'

const faces = 'A23456789TJQKX'
export function composition(settings: Settings) {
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

export function ruleSheet(
  settings: Settings,
  short = false,

  against: Preset = reference(settings),
) {
  const cfg = settings
  const included = includedRules(cfg)
  const changes = differences(cfg, against)
  const penalty = penaltyText(cfg)
  const specials = included
    .filter((id) =>
      ['cut57', 'revolution1729', 'jokerCut', 'spade3', 'cut8', 'classicRevolution'].includes(id),
    )
    .map((id) => featureDescriptions[id].name)
  const title = presetLabel(cfg) + (modified(cfg) ? '（変更あり）' : '（公式）')
  const lines = [
    'QK++　' + title,
    '',
    '【遊び方】',
    ...overview(cfg).map(([label, value]) => label + '　' + value),
    ...(specials.length ? ['特殊役　' + specials.join('・')] : []),
    '誤宣言　' +
      (penalty.endsWith('枚') || penalty === '出した枚数' ? penalty + 'を引く' : penalty),
    openHandsLabel + '　' + (cfg.openHands ? openHandsNotice(cfg) : 'なし'),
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
      const rule = featureDescriptions[id]
      lines.push('・' + rule.name + '　' + rule.description)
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
  return { text: lines.join('\n') }
}
