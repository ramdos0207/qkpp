import { presetVersion } from '../rules/events/catalog.js'
import { hasRule, modified, preset, presets } from '../rules/types'
import { defaults, parse, position, type Content } from './position'

// Deliberately whitelist every field. A shared position includes the deal
// itself, never the editor's metadata, account, invitation or rule modules.
export function portable(value: Content) {
  const pos = position(value)
  if (pos.hands.length > 16) throw new Error('配置の受け渡しは16席までです。席を減らしてください。')
  if (hasRule(pos.settings, 'jokerCut') && pos.field?.cards.join('') === 'X')
    throw new Error('共有時は差し替えが外れ、Xの1枚出しで場が流れます。場を空にしてください。')
  return {
    format: 'QK++/position/1',
    preset: pos.settings.preset,
    presetVersion: pos.settings.presetVersion,
    base: pos.settings.base === 10 ? undefined : pos.settings.base,
    modified: modified(pos.settings),
    hands: pos.hands.map((h) => h.join('')),
    deck: pos.deck.join(''),
    field: pos.field?.cards.join('') || '',
    jokers: pos.field?.jokers || [],
    fieldSeat: pos.field ? pos.field.seat + 1 : null,
    turn: pos.turn + 1,
    revolution: pos.revolution,
    noCpuTurn: value.noCpuTurn || undefined,
  }
}

export function shareLink(value: Content) {
  // All rank/suit characters and setting names in this format are ASCII.
  const token = btoa(JSON.stringify(portable(value)))
    .replaceAll('+', '-')
    .replaceAll('/', '_')
    .replace(/=+$/, '')
  const url = location.origin + location.pathname + '#/learn/editor/load/' + token
  if (url.length > 2048)
    throw new Error('リンクにするには札が多すぎます。配置ファイルに保存してください。')
  return url
}

export const maxSize = 32 * 1024
export type Incoming = { data: Content; custom: boolean }

export function importSetup(text: string, level: number): Incoming {
  if (text.length > maxSize)
    throw new Error('ファイルが大きすぎます。32KB以内の配置ファイルを選んでください。')
  const invalid = '配置を読めません。QK++の配置リンクか配置ファイルを指定してください。'
  let input = text.trim()
  let item: ReturnType<typeof portable>
  try {
    if (!input.startsWith('{')) {
      input = input.split('#/learn/editor/load/').at(-1)!
      if (!/^[A-Za-z0-9_-]+$/.test(input)) throw new Error(invalid)
      input = atob(input.replaceAll('-', '+').replaceAll('_', '/'))
    }
    item = JSON.parse(input)
  } catch {
    throw new Error(invalid)
  }

  if (
    item?.format !== 'QK++/position/1' ||
    item.presetVersion !== presetVersion ||
    typeof item.preset !== 'string' ||
    !Object.hasOwn(presets, item.preset) ||
    (item.base !== undefined &&
      (!Number.isInteger(item.base) || item.base < 2 || item.base > 36)) ||
    !Array.isArray(item.hands) ||
    item.hands.length < 2 ||
    item.hands.length > 16 ||
    ![...item.hands, item.field, item.deck].every(
      (s) => typeof s === 'string' && /^[A2-9TJQKXshdc]*$/.test(s) && parse(s).join('') === s,
    ) ||
    !Array.isArray(item.jokers) ||
    !item.jokers.every((x) => Number.isInteger(x) && x >= 0 && x <= 13) ||
    typeof item.revolution !== 'boolean' ||
    (item.noCpuTurn !== undefined && typeof item.noCpuTurn !== 'boolean') ||
    (item.noCpuTurn && item.hands[1] !== '') ||
    typeof item.modified !== 'boolean' ||
    !Number.isInteger(item.turn) ||
    (item.field ? !Number.isInteger(item.fieldSeat) : item.fieldSeat !== null)
  )
    throw new Error(invalid)

  const turn = item.turn - 1
  const data: Content = {
    ...defaults(level),
    hands: item.hands.map((h) => parse(h).join(' ')),
    deck: parse(item.deck).join(' '),
    field: parse(item.field).join(' '),
    jokers: item.jokers.join(','),
    turn,
    own: turn,
    seat: item.fieldSeat === null ? (turn ? 0 : 1) : item.fieldSeat - 1,
    revolution: item.revolution,
    noCpuTurn: item.noCpuTurn ?? false,
    settings: preset(item.preset),
  }
  if (item.base !== undefined) data.settings.base = item.base
  const checked = position(data)
  if ((checked.field?.jokers?.length || 0) !== item.jokers.length) throw new Error(invalid)
  return { data, custom: item.modified || modified(data.settings) }
}
