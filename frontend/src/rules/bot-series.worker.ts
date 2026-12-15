import { loadEngine } from './local'
import { summarize, type Series, type Outcome } from './bot-series'
import type { View } from './types'
self.onmessage = async ({ data }: { data: Omit<Series, 'games'> }) => {
  try {
    const { setup, total, settings, cap } = data
    const run = await loadEngine()
    for (let i = 0; i < total; i++) {
      const seed = (setup.seed + i) >>> 0
      let report: { view: View } = run({
        op: 'start',
        settings,
        players: setup.seats,
        seed,
        first: null,
      })
      let stop: Outcome['stop'] = 'limit'
      let blank = 0
      while (!report.view.finished && report.view.log.length < cap) {
        const at = report.view.log.length
        report = run({ op: 'auto', count: Math.min(4, cap - at), level: setup.level })
        const view = report.view
        if (view.log.length === at) throw new Error('手順を進められませんでした。')
        self.postMessage({ game: i + 1, moves: view.log.length })
        for (const rec of view.log.slice(at)) {
          if (rec.clear || rec.action.type !== 'pass') blank = 0
          else blank++
        }
        const active = view.hands.length - view.rank.length - view.left.length
        if (!view.finished && !view.field && blank >= 2 * active) {
          stop = 'passes'
          break
        }
      }
      if (report.view.finished) stop = 'won'
      self.postMessage({ result: summarize(report.view, seed, stop) })
    }
    self.postMessage({ complete: true })
  } catch (e) {
    self.postMessage({ failure: (e as Error).message })
  }
}
