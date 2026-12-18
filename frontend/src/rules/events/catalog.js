// Shared by the editor and the reproducible server build.
import { parse, stringify } from 'smol-toml'

export const titles = {
  standard: '素数大富豪（標準）',
  beginner: '素数大富豪（初心者向け）',
  composite: '合成数大富豪',
  semiprime: '半素数大富豪',
  classic: '普通の大富豪',
  doubt: 'ダウト',
  minimal: '最小構成',
}

export function versions(id) {
  if (['standard', 'beginner', 'semiprime'].includes(id)) return ['v3', 'v2', 'v1']
  return id === 'composite' ? ['v2', 'v1'] : ['v1']
}

export function example(id, files, version = versions(id)[0]) {
  if (!versions(id).includes(version))
    throw Error('この版はありません。一覧から選び直してください。')
  const directory = ['classic', 'doubt'].includes(id) ? id : 'prime'
  const read = (dir, name) => {
    const path = Object.keys(files).find((p) => p.endsWith('/' + dir + '/' + name))
    if (!path) throw Error(name + ' がありません。')
    return files[path]
  }
  let toml = read(directory, 'preset.toml')
  const preset = parse(toml)
  const sources = Object.fromEntries(
    preset.rules.map(({ id }) => [id, read(id === 'ranking' ? 'prime' : directory, id + '.ts')]),
  )
  if (version !== versions(id)[0]) {
    // Composite was introduced with the v2 stock and table rules.
    const revision = id === 'composite' ? 'v2' : version
    for (const rule of preset.rules) {
      if (rule.id !== 'stock' && rule.id !== 'table') continue
      rule.version = revision
      sources[rule.id] = read('prime/' + revision, rule.id + '.ts')
    }
    toml = stringify(preset)
  }
  if (id === 'minimal') {
    return {
      toml: stringify({
        name: titles.minimal,
        deck: preset.deck,
        params: preset.params,
        rules: [
          preset.rules[0],
          preset.rules[2],
          { id: 'play', rule: 'そのまま出す', version: 'v1' },
        ],
        events: {
          onStart: ['stock'],
          onPlay: ['play'],
          OnLeave: ['ranking'],
          onResolve: ['ranking'],
        },
        actions: [{ id: 'play', type: 'button', label: '出す' }],
      }),
      sources: {
        stock: sources.stock,
        ranking: sources.ranking,
        play: `export function onPlay(): void {
  const cards = action.cards
  for (let i = 0; i < cards.length; i++) cards[i].move(field)
  return accept()
}
`,
      },
    }
  }
  if (['beginner', 'composite', 'semiprime'].includes(id)) {
    preset.name = titles[id]
    // No ordinary numbers without a factorization. Special plays run before this check.
    if (id === 'composite') preset.params.kind = ''
    if (id === 'beginner') {
      preset.deck.cards = Object.fromEntries(
        Array.from('2468TQ').flatMap((rank) => [
          [rank + 'd', 0],
          [rank + 'c', 0],
        ]),
      )
      preset.deck.copies = { playersPerCopy: 4, minCardsPerPlayer: 11 }
      preset.params.penalty = 1
    }
    if (id === 'semiprime') preset.params.kind = 'semiprime'
    toml = stringify(preset)
  }
  return { toml, sources }
}

// Never submit unrelated files from a draft or a previously imported project.
export function placedFiles({ toml, sources }) {
  const preset = parse(toml)
  const ids = new Set((preset.rules ?? []).map(({ id }) => id))
  // Legacy projects may still have a strategy. Keep it for local trials only.
  if (preset.bot?.source) {
    if (preset.bot.simulation) preset.simulation = preset.bot.simulation
    delete preset.bot
    toml = stringify(preset)
  }
  return {
    toml,
    sources: Object.fromEntries(Object.entries(sources).filter(([id]) => ids.has(id))),
  }
}
