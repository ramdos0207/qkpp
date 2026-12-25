import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { build, type Plugin } from 'vite'

type Package = { name: string; version: string; identifier: string }
type Entry = Package & { group: 'client' | 'math' | 'rules' | 'server'; texts: string[] }
export type Licenses = {
  entries: (Omit<Entry, 'texts'> & { notices: number[] })[]
  texts: string[]
}

const fileName = 'licenses.json'

function collect(root: string, bundled: (Package & { text?: string })[]): Licenses {
  const read = (path: string) => readFileSync(join(root, path), 'utf8')
  const entries: Entry[] = bundled.map(({ name, version, identifier, text }) => {
    if (name === 'qrcode-generator') {
      text = read('src/play/qrcode-notice.txt')
      if (!text.startsWith(name + ' ' + version + '\n')) throw Error('Update qrcode-notice.txt')
    }
    if (name === '@lucide/svelte' && text?.includes('Feather')) identifier = 'ISC / MIT (Feather)'
    return { group: 'client', name, version, identifier, texts: [text ?? ''] }
  })

  // Vite reports JS modules, but not CSS imports, injected helpers or public assets.
  function extra(name: string, ...files: string[]) {
    const dir = 'node_modules/' + name + '/'
    const { version, license } = JSON.parse(read(dir + 'package.json'))
    const texts = files.map((file) => read(dir + file))
    entries.push({ group: 'client', name, version, identifier: license, texts })
  }
  for (const [, name] of read('src/base.css').matchAll(/@import ['"](@fontsource\/[^/]+)\//g))
    if (!entries.some((entry) => entry.name === name)) extra(name, 'LICENSE')
  extra('vite', 'LICENSE.md')
  extra('rolldown', 'LICENSE', 'THIRD-PARTY-LICENSE')
  const logo = read('public/traq-logo.svg').match(/<!--([\s\S]*?)-->/)?.[1]
  entries.push({
    group: 'client',
    name: 'traQ ロゴ',
    version: '',
    identifier: 'MIT',
    texts: [logo ?? ''],
  })

  // The compiler image installs the dependencies from rules, including devDependencies.
  const rules = JSON.parse(read('../rules/package-lock.json')).packages
  for (const path of Object.keys(rules)) {
    if (!path) continue
    const name = path.split('node_modules/').at(-1)!
    const { version, license } = rules[path]
    if (entries.some((item) => item.name === name && item.version === version)) continue
    const dir = '../rules/' + path + '/'
    if (JSON.parse(read(dir + 'package.json')).version !== version)
      throw Error('Run npm --prefix rules ci to update ' + name)
    const runtime = name === 'assemblyscript'
    const texts = runtime
      ? [read('../rules/assemblyscript/LICENSE'), read('../rules/assemblyscript/NOTICE')]
      : [read(dir + 'LICENSE')]
    // long ships its copyright notices in the source header.
    if (name === 'long')
      texts.unshift(
        read(dir + 'index.js')
          .match(/Copyright .+/g)
          ?.join('\n') ?? '',
      )
    entries.push({
      group: 'rules',
      name: runtime ? 'AssemblyScript' : name,
      version,
      identifier: license,
      texts,
    })
  }

  // Docker collects these in its Rust stage. Local builds use the same script.
  const rust = process.env.QK_RUST_LICENSES
    ? readFileSync(process.env.QK_RUST_LICENSES, 'utf8')
    : execFileSync(process.execPath, [join(root, 'scripts/rust-licenses.mjs')], {
        encoding: 'utf8',
        maxBuffer: 32 * 1024 * 1024,
      })
  entries.push(...JSON.parse(rust))

  // Many crates share the same Apache license. Cache each distinct text only once.
  const texts: string[] = []
  const packages = entries
    .sort((a, b) => a.name.localeCompare(b.name, 'en'))
    .map(({ texts: files, ...pkg }) => {
      if (!pkg.identifier || !files.length || files.some((file) => !file.trim()))
        throw Error('Missing license: ' + pkg.name + ' ' + pkg.version)
      const notices = files.map((file) => {
        const index = texts.indexOf(file)
        return index < 0 ? texts.push(file) - 1 : index
      })
      return { ...pkg, notices }
    })
  return { entries: packages, texts }
}

export function licenses(): Plugin {
  let root: string
  return {
    name: 'qk-licenses',
    config: () => ({ build: { license: { fileName } } }),
    configResolved(config) {
      root = config.root
    },
    generateBundle: {
      order: 'post',
      handler(_, bundle) {
        const asset = bundle[fileName]
        if (asset?.type !== 'asset') throw Error('Missing Vite license report')
        asset.source = JSON.stringify(collect(root, JSON.parse(asset.source.toString())))
      },
    },
    configureServer(server) {
      // The dev server has no production module graph. Build it once on first request.
      let cached: Promise<string> | undefined
      async function generate() {
        const result = await build({ root, logLevel: 'error', build: { write: false } })
        const asset = [result]
          .flat()
          .flatMap((r) => ('output' in r ? r.output : []))
          .find((file) => file.fileName === fileName)
        if (asset?.type !== 'asset') throw Error('Missing license report')
        return asset.source.toString()
      }
      server.middlewares.use('/' + fileName, async (_, res, next) => {
        try {
          cached ??= generate()
          const source = await cached
          res.setHeader('Content-Type', 'application/json')
          res.end(source)
        } catch (error) {
          cached = undefined
          next(error)
        }
      })
    },
  }
}
