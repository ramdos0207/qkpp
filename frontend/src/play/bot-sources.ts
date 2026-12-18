import auto from '../../../rules/bots/auto.ts?raw'
import example from '../../../rules/bots/example.ts?raw'
import { strategies } from '../../../rules/bots/catalog.json'
import patterns from '../../../rules/bots/patterns.json'
import { strategySource } from '../../../rules/bots/source.js'
import { titles } from '../rules/events/catalog.js'

const files = import.meta.glob<string>('../../../rules/bots/strategies/*.ts', {
  eager: true,
  query: '?raw',
  import: 'default',
})

export const examples = [
  { id: 'example', name: '最小のコード', source: () => example },
  { id: 'auto', name: '汎用の戦略', source: () => auto },
  ...[...new Set(Object.values(strategies))].map((id) => ({
    id,
    name: id === 'prime' ? '素数大富豪' : titles[id as keyof typeof titles],
    source: (): string =>
      strategySource(
        id,
        (name: string) => files['../../../rules/bots/strategies/' + name + '.ts'],
        patterns,
      ),
  })),
]

export function exampleId(preset?: string) {
  return strategies[preset as keyof typeof strategies] ?? 'auto'
}

export function exampleBot(preset?: string) {
  const id = exampleId(preset)
  return examples.find((item) => item.id === id)?.source() ?? auto
}
