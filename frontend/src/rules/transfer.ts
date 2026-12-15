import { activeRules, moduleKey, preset, validateDraft, type Settings } from './types'
import { parseCards, wants, type Scenario, type Suite } from './samples'
import type { Sources } from './sources'

const format = 'qkpp-rules/1'
const maxFile = 512 * 1024
export interface Project {
  name: string
  seats: number
  settings: Settings
  suite?: Suite
  sources: Sources
}

function check(valid: unknown, message = 'QK++のルールファイルを選んでください。'): asserts valid {
  if (!valid) throw new Error(message)
}
const short = (str: unknown, size: number) =>
  typeof str === 'string' && str.length <= size && !/[\x00-\x1f\x7f]/u.test(str)
const within = (v: number, max: number, min = 0) => Number.isInteger(v) && v >= min && v <= max

function readCases(suite: Suite): Suite {
  check(suite && within(suite.players, 16, 2) && short(suite.name, 40))
  check(
    Array.isArray(suite.scenarios) && within(suite.scenarios.length, 12, 1),
    '比較用の局面は1〜12件にしてください。',
  )
  return {
    name: suite.name,
    players: suite.players,
    scenarios: suite.scenarios.map((s, i): Scenario => {
      check(
        s &&
          short(s.play, 128) &&
          short(s.field, 128) &&
          short(s.expect, 160) &&
          (!s.expect || s.expect.startsWith('=') || wants.some(([k]) => k === s.expect)) &&
          [s.revolution, s.drew, s.all].every((v) => typeof v === 'boolean') &&
          (s.hand == null || within(s.hand, 128, 1)) &&
          within(s.remaining, 1024),
        '比較用の' + (i + 1) + '件目の札、枚数、期待する判定を確認してください。',
      )
      const { play, field, revolution, drew, all, hand, remaining, expect } = s
      if (s.history !== undefined)
        check(
          Array.isArray(s.history) && s.history.length <= 8,
          '判定用の履歴は8手までにしてください。',
        )
      const history = s.history?.map((h) => {
        check(
          h &&
            short(h.text, 256) &&
            within(h.seat, suite.players - 1) &&
            typeof h.clear === 'boolean' &&
            typeof h.revolution === 'boolean',
          '履歴の席や札を確認してください。',
        )
        check(within(parseCards(h.text).length, 128, 1), '履歴の札を1〜128枚にしてください。')
        return { text: h.text, seat: h.seat, clear: h.clear, revolution: h.revolution }
      })
      for (const v of [s.turn, s.fieldSeat])
        check(
          v === undefined || within(v, suite.players - 1),
          '手番と場の席を人数に合わせてください。',
        )
      return {
        play,
        field,
        revolution,
        drew,
        all,
        hand: hand ?? null,
        remaining,
        expect,
        history,
        turn: s.turn,
        fieldSeat: s.fieldSeat,
      }
    }),
  }
}

// Only the trusted engine inside the disposable worker loads embedded Wasm.
// Take its normalized response to avoid retaining unknown fields or defaults.
export function normalize(settings: unknown) {
  return new Promise<Settings>((resolve, reject) => {
    const worker = new Worker(new URL('./trial.worker.ts', import.meta.url), { type: 'module' })
    function stop() {
      clearTimeout(timer)
      worker.terminate()
    }
    const timer = setTimeout(() => {
      stop()
      reject(new Error('確認に時間がかかっています。ファイルか通信状況を確認してください。'))
    }, 12000)
    worker.onerror = () => {
      stop()
      reject(new Error('ルールを確認できません。アプリを更新して再度お試しください。'))
    }
    worker.onmessage = ({ data }) => {
      stop()
      if (data.error) reject(new Error(data.error))
      else resolve(data.data)
    }
    try {
      worker.postMessage({ op: 'validate', settings })
    } catch {
      stop()
      reject(new Error('ルールファイルの構造を確認してください。'))
    }
  })
}

export async function readProject(file: File): Promise<Project> {
  check(file.size <= maxFile, 'ルールファイルは512KiBまでです。')
  let parsed
  try {
    parsed = JSON.parse(await file.text())
  } catch {
    throw new Error('ファイルを読めません。QK++で保存したJSONを選んでください。')
  }
  check(parsed?.format === format && short(parsed.name, 40) && parsed.name.trim())
  check(
    within(parsed.seats, 16, 2) &&
      parsed.settings &&
      Object.keys(preset()).every((key) => Object.hasOwn(parsed.settings, key)),
  )
  const settings = await normalize(parsed.settings)
  settings.systemRules = activeRules(settings)
  const issue = validateDraft(settings)
  check(!issue, issue)
  const suite = parsed.suite === undefined ? undefined : readCases(parsed.suite)
  const sources: Sources = {}
  if (parsed.sources !== undefined) {
    check(Array.isArray(parsed.sources) && parsed.sources.length === settings.modules.length)
    settings.modules.forEach((m, i) => {
      const item = parsed.sources[i]
      if (item === null) return
      check(
        item &&
          item.hash === m.hash &&
          typeof item.source === 'string' &&
          new TextEncoder().encode(item.source).length <= 8192 &&
          short(item.sample, 128) &&
          short(item.field, 128),
        '同梱されたソースの形式を確認してください。',
      )
      sources[moduleKey(m)] = {
        source: item.source,
        replaces: m.replaces,
        params: structuredClone(m.params),
        sample: item.sample,
        field: item.field,
      }
    })
  }
  return { name: parsed.name.trim(), seats: parsed.seats, settings, suite, sources }
}

export function writeProject({ name, seats, settings, sources, suite }: Project): Blob {
  const issue = validateDraft(settings)
  check(!issue, issue)
  check(within(seats, 16, 2), '試し対局の人数は2〜16人です。')
  check(short(name, 40) && name.trim(), 'ファイル用の名前を40文字以内で指定してください。')
  const editors = settings.modules.map((m) => {
    const entry = sources[moduleKey(m)]
    if (!entry) return null
    const { source, sample, field } = entry
    check(
      new TextEncoder().encode(source).length <= 8192 && short(sample, 128) && short(field, 128),
      'ソースか試した手が長すぎます。ソースを外して保存してください。',
    )
    return { hash: m.hash, source, sample, field }
  })
  const bundle = {
    format,
    name: name.trim(),
    seats,
    // Keep this selection stable if a new default is added to a preset.
    settings: { ...settings, systemRules: activeRules(settings) },
    suite: suite ? readCases(suite) : undefined,
    sources: editors.some(Boolean) ? editors : undefined,
  }
  const blob = new Blob([JSON.stringify(bundle, null, 2) + '\n'], { type: 'application/json' })
  check(blob.size <= maxFile, '512KiBを超えました。ソースを外すか、ルールを減らしてください。')
  return blob
}
