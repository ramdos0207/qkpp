import { activeRules, hasRule, modified, preset, presets, systemRules } from '../rules/types'
import { defaults, parse, position, type Content } from './position'

// Deliberately whitelist every field. A shared position includes the deal
// itself, never the editor's metadata, account, invitation or rule modules.
export function portable(value: Content) {
  const pos = position(value)
  if (pos.hands.length > 16) throw new Error('配置の受け渡しは16席までです。席を減らしてください。')
  if (hasRule(pos.settings, 'jokerCut') && pos.field?.cards.join('') === 'X')
    throw new Error('共有時は差し替えが外れ、Xの1枚出しで場が流れます。場を空にしてください。')
  const rules = activeRules(pos.settings)
  const changed = rules.join() !== activeRules(preset(pos.settings.preset)).join()
  return {
    format: 'QK++/position/1',
    preset: pos.settings.preset,
    // The IDs determine whether a field is raw cards, a group, or a number.
    // Retain the empty array: absence denotes the original preset instead.
    systemRules: pos.settings.systemRules ?? (changed ? rules : undefined),
    base: pos.settings.base === 10 ? undefined : pos.settings.base,
    modified: modified(pos.settings),
    hands: pos.hands.map((h) => h.join('')),
    deck: pos.deck.join(''),
    field: pos.field?.cards.join('') || '',
    jokers: pos.field?.jokers || [],
    fieldSeat: pos.field ? pos.field.seat + 1 : null,
    turn: pos.turn + 1,
    revolution: pos.revolution,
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
    typeof item.preset !== 'string' ||
    !Object.hasOwn(presets, item.preset) ||
    (item.systemRules !== undefined &&
      (!Array.isArray(item.systemRules) ||
        item.systemRules.length > Object.keys(systemRules).length ||
        item.systemRules.length !== new Set(item.systemRules).size ||
        !item.systemRules.every((r) => typeof r === 'string' && Object.hasOwn(systemRules, r)))) ||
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
    settings: preset(item.preset),
  }
  if (item.base !== undefined) data.settings.base = item.base
  if (item.systemRules !== undefined) data.settings.systemRules = item.systemRules
  const checked = position(data)
  if ((checked.field?.jokers?.length || 0) !== item.jokers.length) throw new Error(invalid)
  return { data, custom: item.modified || modified(data.settings) }
}
