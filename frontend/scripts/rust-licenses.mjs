// Run in the Rust build stage, where Cargo's source cache is available.
import { execFileSync } from 'node:child_process'
import { readFileSync, readdirSync } from 'node:fs'
import { dirname, join } from 'node:path'

const root = new URL('../../', import.meta.url)
function run(program, args) {
  return execFileSync(program, args, { cwd: root, encoding: 'utf8', maxBuffer: 32 * 1024 * 1024 })
}

// Use the same targets as the binaries, excluding tests, build scripts and proc macros.
function dependencies(pkg, ...target) {
  const tree = run('cargo', [
    'tree',
    '--frozen',
    '-p',
    pkg,
    ...target,
    '--edges',
    'normal,no-proc-macro',
    '--prefix',
    'none',
    '--format',
    '{p}',
  ])
  return new Set(
    tree
      .trim()
      .split('\n')
      .map((line) => line.split(' (')[0]), // Strip local paths and Cargo's duplicate markers.
  )
}

const math = dependencies('qk-math', '--target', 'wasm32-unknown-unknown')
const server = dependencies('qk-server')
const remaining = new Set([...math, ...server])
const { packages } = JSON.parse(run('cargo', ['metadata', '--frozen', '--format-version', '1']))
const docs = join(run('rustc', ['--print', 'sysroot']).trim(), 'share/doc/rust')
const license = (id) => readFileSync(join(docs, 'licenses', id + '.txt'), 'utf8')
const apache = license('Apache-2.0')
const entries = [
  {
    group: 'math',
    name: 'Rust standard library',
    version: run('rustc', ['--version']).split(' ')[1],
    identifier: 'Apache-2.0',
    texts: [
      'Copyright The Rust Project Developers (https://thanks.rust-lang.org/)',
      apache,
      // Additional terms for the in-tree files identified in COPYRIGHT-library.html.
      license('Unicode-3.0'),
      license('LLVM-exception'),
      license('BSD-2-Clause'),
    ],
  },
]

for (const pkg of packages) {
  const { name, version } = pkg
  const key = name + ' v' + version
  if (!remaining.delete(key) || !pkg.source) continue
  const dir = dirname(pkg.manifest_path)
  const files = readdirSync(dir, { withFileTypes: true })
    .filter((f) => f.isFile() && /^(licen[sc]e|copying|unlicense|copyright|notice)/i.test(f.name))
    .map((f) => f.name)
    .sort()
  const texts = files.map((file) => readFileSync(join(dir, file), 'utf8'))
  let identifier = pkg.license
  // These crates offer Apache-2.0 but ship the license only at the workspace root.
  if (
    !texts.length &&
    ['wasmi', 'wasmi_collections', 'wasmi_core', 'wasmi_ir', 'wasmparser'].includes(name) &&
    identifier?.split(/ OR |\//).includes('Apache-2.0')
  ) {
    identifier = 'Apache-2.0'
    texts.push(apache)
  }
  if (!identifier || !texts.length || texts.some((t) => !t.trim()))
    throw Error('Missing license: ' + key)
  entries.push({ group: math.has(key) ? 'math' : 'server', name, version, identifier, texts })
}
if (remaining.size) throw Error('Missing Cargo metadata: ' + [...remaining].join(', '))
process.stdout.write(JSON.stringify(entries))
