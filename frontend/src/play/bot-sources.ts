import auto from '../../../rules/bots/auto.ts?raw'
import prime from '../../../rules/bots/strategies/prime.ts?raw'
import composite from '../../../rules/bots/strategies/composite.ts?raw'
import semiprime from '../../../rules/bots/strategies/semiprime.ts?raw'
import classic from '../../../rules/bots/strategies/classic.ts?raw'
import minimal from '../../../rules/bots/strategies/minimal.ts?raw'
import doubt from '../../../rules/bots/strategies/doubt.ts?raw'

import { strategies } from '../../../rules/bots/catalog.json'
export const examples = { auto, prime, composite, semiprime, classic, doubt, minimal }
export function exampleBot(preset?: string) {
  const key = strategies[preset as keyof typeof strategies] as keyof typeof examples
  return examples[key] ?? auto
}
