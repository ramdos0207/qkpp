import type { Settings } from '../rules/types'

// Server responses and local presets may use different property orders.
// Arrays retain their order because the order of rule modules matters.
export function settingsKey(value: unknown) {
  return JSON.stringify(value, (_, item) => {
    if (item && typeof item === 'object' && !Array.isArray(item))
      return Object.fromEntries(
        Object.keys(item)
          .sort()
          .map((key) => [key, item[key]]),
      )
    return item
  })
}

function fingerprint(s: Settings) {
  // The hash identifies the Wasm. Do not serialize its bytes for every
  // keystroke. Also compare names and parameters shown in the editor.
  return settingsKey({
    ...s,
    modules: s.modules.map((m) => [m.name, m.hash, m.replaces, m.params]),
  })
}

// A room may get a new clock or new participants during editing. Keep only
// rule snapshots, never other settings, seats, readiness or invitation keys.
export class RuleHistory {
  private steps: { settings: Settings; key: string }[]
  private at = 0
  private field: EventTarget | null = null
  private incomplete = false
  private revision = 0

  constructor(s: Settings) {
    this.steps = [{ settings: structuredClone(s), key: fingerprint(s) }]
  }

  record(s: Settings, valid: boolean, field: EventTarget | null) {
    const key = fingerprint(s)
    this.incomplete = !valid
    if (valid && this.steps[this.at].key !== key) {
      this.revision++
      // Many updates while editing one input are a single change. A cleared
      // number or unfinished deck string should never become a redo target.
      const combine = field !== null && this.field === field && this.at > 0
      this.steps = this.steps.slice(0, this.at + (combine ? 0 : 1)).slice(-12)
      if (this.steps.at(-1)?.key !== key) {
        this.steps.push({ settings: structuredClone(s), key })
      }
      this.at = this.steps.length - 1
      this.field = field
    }
    return {
      revision: this.revision,
      undo: this.incomplete || this.at > 0,
      redo: !this.incomplete && this.at + 1 < this.steps.length,
    }
  }

  endInput() {
    this.field = null
  }

  move(direction: -1 | 1) {
    if (this.incomplete && direction > 0) return
    const target = this.incomplete ? this.at : this.at + direction
    if (!this.steps[target]) return
    this.at = target
    this.field = null
    this.incomplete = false
    return structuredClone(this.steps[target].settings)
  }
}
