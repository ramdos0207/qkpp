import builtins from './builtins.json'
import { normalize } from './transfer'
import {
  activeRules,
  moduleKey,
  preset,
  presets,
  systemRules,
  validateDraft,
  withModules,
  type Settings,
  type Module,
  type SystemRule,
} from './types'

const known = builtins as Module[]
const limit = 3000

// No user strings other than validated card lists. Never include executable
// bytes, saved names, trial scores, private hands, sample positions or keys.
export function recipeLink(settings: Settings, seats: number) {
  if (validateDraft(settings) || !Number.isInteger(seats) || seats < 2 || seats > 16) return ''
  const params = withModules(settings, settings.modules)
  const modules: string[] = []
  for (const m of settings.modules) {
    const official = known.find(
      (k) => k.hash === m.hash && moduleKey(k) === moduleKey(m) && k.wasm === m.wasm,
    )
    if (!official) return ''
    modules.push(official.hash)
  }
  const {
    preset: base,
    handSize,
    decks,
    jokers,
    deck,
    penalty,
    refill,
    allow,
    openHands,
  } = settings
  const data = [
    1,
    seats,
    base,
    activeRules(settings),
    settings.base,
    handSize,
    decks,
    jokers,
    deck === preset(base).deck ? '' : deck,
    penalty,
    refill,
    allow,
    openHands,
    modules,
    params.params,
    params.lists,
  ]
  const token = btoa(
    Array.from(new TextEncoder().encode(JSON.stringify(data)), (n) => String.fromCharCode(n)).join(
      '',
    ),
  )
    .replaceAll('+', '-')
    .replaceAll('/', '_')
    .replaceAll('=', '')
  return token.length <= limit
    ? location.origin + location.pathname + '#/rules/compose/link/' + token
    : ''
}

export async function readRecipe(token: string) {
  const invalid = new Error(
    '構成リンクが不完全か、アプリの版が違います。作成者にルールファイルを依頼してください。',
  )
  if (!token || token.length > limit || !/^[a-z0-9_-]+$/i.test(token)) throw invalid
  try {
    const raw = atob(token.replaceAll('-', '+').replaceAll('_', '/'))
    const [
      v,
      seats,
      base,
      rules,
      radix,
      handSize,
      decks,
      jokers,
      deck,
      penalty,
      refill,
      allow,
      openHands,
      hashes,
      params,
      lists,
    ] = JSON.parse(
      new TextDecoder('utf-8', { fatal: true }).decode(
        Uint8Array.from(raw, (c) => c.charCodeAt(0)),
      ),
    )
    if (
      v !== 1 ||
      !Number.isInteger(seats) ||
      seats < 2 ||
      seats > 16 ||
      typeof base !== 'string' ||
      !Object.hasOwn(presets, base) ||
      !Array.isArray(rules) ||
      !rules.every((k) => typeof k === 'string' && Object.hasOwn(systemRules, k)) ||
      !Array.isArray(hashes) ||
      hashes.length > 24 ||
      typeof deck !== 'string'
    )
      throw invalid
    const modules = hashes.map((hash) => {
      const found = known.find((m) => m.hash === hash)
      if (!found) throw invalid
      return found
    })
    const template = preset(base as keyof typeof presets)
    const has = (id: SystemRule) => rules.includes(id)
    // Only locally bundled code can be resolved from a hash. Pass all values
    // through the same isolated engine used for imported rule files.
    const settings = await normalize({
      ...template,
      systemRules: rules,
      base: radix,
      handSize,
      decks,
      jokers,
      deck: deck || template.deck,
      penalty,
      refill,
      allow,
      openHands,
      modules,
      params,
      lists,
      factors: has('factors'),
      cut57: has('cut57'),
      revolution1729: has('revolution1729'),
      lockPass: has('passLock'),
      firstWin: has('firstWin'),
    })
    if (validateDraft(settings)) throw invalid
    return { name: '', settings, seats, sources: {} }
  } catch {
    throw invalid
  }
}
