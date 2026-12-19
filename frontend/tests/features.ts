import { test } from '@playwright/test'
import { parseFeatures } from '../src/features'

// Assert the requested build configuration independently of the rendered UI.
export const flags = parseFeatures(process.env.VITE_FEATURES)
export function requireFeatures(...keys: (keyof typeof flags)[]) {
  for (const key of keys) test.skip(!flags[key], 'Requires ' + key)
}
