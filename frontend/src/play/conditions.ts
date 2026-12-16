import type { Settings, View } from '../rules/types'
import { response, opening } from './mode'

export function fieldHint(cfg: Settings, { field, revolution }: View, smart: boolean) {
  return field ? response(cfg, field, revolution, smart) : opening(cfg)
}
