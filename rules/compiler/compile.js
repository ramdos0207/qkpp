import { parse } from 'smol-toml'
import { versionedWasm } from './wasm.js'

export const RULE_SDK_VERSION = 1

// Each placement is an AssemblyScript module. Let asc resolve signatures,
// imports and type errors, including between common functions.
export async function compile(toml, sources, sdk) {
  const { default: asc } = await import('assemblyscript/asc')
  const preset = parse(toml)
  const files = new Map([['sdk.ts', sdk]])
  const ids = new Map()
  const exports = new Map()
  const locations = new Map()
  const events = new Set([
    'onStart',
    'onTurnStart',
    'onPlay',
    'onResolve',
    'onTimeup',
    'onLeave',
    'onGameEnd',
    'onView',
  ])
  const valid = (s) => typeof s === 'string' && /^[A-Za-z_]\w*$/.test(s)
  for (const { id, rule, version } of preset.rules ?? []) {
    if (!valid(id) || ids.has(id) || !rule || !version)
      throw Error('ルール名、版、重複のないファイル名（拡張子なし）を指定してください。')
    const source = sources[id]
    if (typeof source !== 'string') throw Error(id + '.ts がありません。ルールを追加してください。')
    ids.set(id, 'r' + ids.size)
    for (const [, name] of source.matchAll(/\bexport\s+function\s+(\w+)/g)) {
      if (!exports.has(name)) exports.set(name, [])
      exports.get(name).push(id)
    }
  }
  if (preset.bot !== undefined)
    throw Error('[bot] の source は指定できません。戦略はbotとして個別にビルドしてください。')
  const functions = Object.entries(preset.functions ?? {})
  for (const [key, id] of functions)
    if (!valid(key) || !exports.get(key)?.includes(id))
      throw Error(key + ' の提供元を確認してください。')
  const imports = Array.from(sdk.matchAll(/^export (?:const|class|function) (\w+)/gm), (m) => m[1])
  for (const [id, file] of ids) {
    const common = functions
      .filter(([name, provider]) => provider !== id && !exports.get(name)?.includes(id))
      .map(([name, provider]) => 'import { ' + name + ' } from "./' + ids.get(provider) + '"')
    locations.set(file, { id, offset: common.length + 2 })
    files.set(
      file + '.ts',
      [
        'import { ' + imports.join(',') + ' } from "./sdk"',
        'const local = new Local("' + id + '")',
        ...common,
        sources[id],
      ].join('\n'),
    )
  }
  const entry = ['import { players, emit } from "./sdk"']
  for (const file of ids.values()) entry.push('import * as ' + file + ' from "./' + file + '"')
  for (const [key, list] of Object.entries(preset.events ?? {})) {
    if (!events.has(key) || !Array.isArray(list)) throw Error('未定義のイベントです。' + key)
    for (const [i, id] of list.entries()) {
      if (!exports.get(key)?.includes(id)) throw Error(id + '.ts に ' + key + ' がありません。')
      entry.push(
        'export function ' +
          key +
          '_' +
          i +
          '(seat:i32):i32{' +
          ids.get(id) +
          '.' +
          key +
          '(' +
          (key === 'onLeave' ? 'players[seat]' : '') +
          ');return 0}',
      )
    }
  }
  const hooks = new Map()
  function hook(name, type, seat = false, owner) {
    if (name === undefined) return
    const providers = exports.get(name) ?? []
    const id = owner ?? (providers.length === 1 ? providers[0] : undefined)
    if (!valid(name) || !providers.includes(id) || events.has(name))
      throw Error(name + ' の提供元を1つ指定してください。')
    const ref = ids.get(id) + '.' + name + '(' + (seat ? 'players[seat]' : '') + ')'
    const code =
      type === 'options'
        ? 'const opts:i32[]=' + ref + ';emit(opts.join(","));return 0'
        : type === 'string'
          ? 'emit(' + ref + ');return 0'
          : type === 'void'
            ? ref + ';return 0'
            : type === 'bool'
              ? 'const ok:bool=' + ref + ';return ok?1:0'
              : 'return ' + ref
    if (hooks.has(name) && hooks.get(name) !== code) throw Error(name + ' の指定が重複しています。')
    hooks.set(name, code)
  }
  function visit(o) {
    for (const k of ['visible', 'enabled', 'required', 'min', 'max', 'value', 'label']) {
      if (o[k]?.fn)
        hook(
          o[k].fn,
          ['value', 'label'].includes(k) ? 'string' : ['min', 'max'].includes(k) ? 'int' : 'bool',
          o.position === 'player',
          o[k].rule,
        )
    }
    if (o.options?.fn) hook(o.options.fn, 'options', false, o.options.rule)
    hook(o.onClick, 'void', false, o.rule)
    hook(o.notation, 'string')
    for (const item of o.inputs ?? o.fields ?? []) visit(item)
    if (o.declaration) visit(o.declaration)
  }
  for (const k of ['actions', 'displays', 'groups']) for (const item of preset[k] ?? []) visit(item)
  for (const [name, code] of hooks)
    entry.push('export function ui_' + name + '(seat:i32):i32{' + code + '}')
  files.set('main.ts', entry.join('\n'))
  let bytes
  const result = await asc.main(
    [
      'main.ts',
      '--outFile',
      'main.wasm',
      '--runtime',
      'stub',
      '--maximumMemory',
      '16',
      '--noColors',
      '--noUnsafe',
      '-O1',
    ],
    {
      readFile: (name) => files.get(name) ?? null,
      listFiles: () => [],
      writeFile: (name, b) => {
        if (name === 'main.wasm') bytes = b
      },
    },
  )
  if (result.error || !bytes) {
    const message = result.stderr
      .toString()
      .split('\n\n')
      .map((diagnostic) => {
        // asc prints the location after the excerpt. Both use the module's
        // line numbers, including the imports we added above the user's code.
        const at = /^ +└─ in (r\d+)\.ts\((\d+),(\d+)\)$/m.exec(diagnostic)
        const origin = at && locations.get(at[1])
        if (!origin || +at[2] <= origin.offset) return diagnostic
        const line = +at[2] - origin.offset
        return diagnostic
          .replace(at[0], '   └─ in ' + origin.id + '.ts(' + line + ',' + at[3] + ')')
          .replace(/^( +)(\d+)(?= │)/m, (_, space, n) => space + String(line).padStart(n.length))
      })
      .join('\n\n')
    throw Error(message.slice(0, 3000))
  }
  return { preset, wasm: versionedWasm(bytes, 'qk.rule.sdk', RULE_SDK_VERSION) }
}
