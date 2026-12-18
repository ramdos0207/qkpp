import auto from '../../../rules/bots/auto.ts?raw'
import example from '../../../rules/bots/example.ts?raw'
import { profiles, strategies } from '../../../rules/bots/catalog.json'
import patterns from '../../../rules/bots/patterns.json'
import { strategySource } from '../../../rules/bots/source.js'

const files = import.meta.glob<string>('../../../rules/bots/strategies/**/*.ts', {
  eager: true,
  query: '?raw',
  import: 'default',
})

export const examples = [
  { id: 'example', name: '最小のコード', level: 0, source: () => example },
  { id: 'auto', name: '汎用の戦略', level: 0, source: () => auto },
  ...[...new Set(Object.values(strategies))].flatMap((key) =>
    (key === 'minimal' ? [profiles[2]] : profiles).map((profile) => ({
      id: key + '/' + profile.id,
      name: profile.name + '（level ' + profile.level + '）',
      level: profile.level,
      source: (): string =>
        strategySource(
          key,
          profile,
          (name: string) => files['../../../rules/bots/' + name + '.ts'],
          patterns,
        ),
    })),
  ),
]

export function exampleId(preset?: string, level = 3) {
  const key = strategies[preset as keyof typeof strategies]
  const profile = profiles.find((p) => p.level === (key === 'minimal' ? 3 : level))
  return key && profile ? key + '/' + profile.id : 'auto'
}

export function exampleBot(preset?: string, level = 3) {
  const id = exampleId(preset, level)
  return examples.find((item) => item.id === id)?.source() ?? auto
}
