import type { SyntaxNode, Tree } from '@lezer/common'
import { highlightTree, tagHighlighter, tags } from '@lezer/highlight'
import { parser } from '@lezer/javascript'
import { parser as toml } from 'lezer-toml'
import rules from '../rules/events/sdk.as?raw'
import bot from '../../../rules/bots/sdk.ts?raw'

export type Language = 'toml' | 'rule' | 'bot'
const assembly = parser.configure({ dialect: 'ts' })
export function parseCode(source: string, language: Language) {
  return (language === 'toml' ? toml : assembly).parse(source)
}

const colors = tagHighlighter([
  { tag: [tags.keyword, tags.attributeName], class: 'keyword' },
  { tag: [tags.string, tags.regexp], class: 'string' },
  { tag: [tags.number, tags.bool, tags.typeName, tags.null], class: 'value' },
  { tag: tags.comment, class: 'comment' },
])

// Only paint the visible lines. Leave escaping to Svelte, including for
// comments and strings from downloaded projects.
export function highlight(source: string, tree: Tree, from: number, to: number, markers: number[]) {
  const parts: { text: string; style: string }[] = []
  const visible = markers.filter((pos) => pos >= from && pos < to).sort((a, b) => a - b)
  let start = from
  function add(end: number, style = '') {
    for (const pos of visible) {
      if (pos < start || pos >= end || source[pos] === '\n') continue
      if (pos > start) parts.push({ text: source.slice(start, pos), style })
      const word = /^[\w$]+|^./u.exec(source.slice(pos, end))?.[0] ?? ''
      parts.push({ text: word, style: style + ' invalid' })
      start = pos + word.length
    }
    if (end > start) parts.push({ text: source.slice(start, end), style })
    start = end
  }
  highlightTree(
    tree,
    colors,
    (a, b, style) => {
      add(a)
      add(b, style)
    },
    from,
    to,
  )
  add(to)
  return parts
}

type Signature = { params: string[]; result: string }
type Signatures = Map<string, Signature>

// ParamList's direct commas skip nested function types (e.g. sampleWith)
// and expressions in default arguments.
function declarations(source: string, tree: Tree, sdk = false) {
  const functions: Signatures = new Map()
  const text = (n: SyntaxNode) => source.slice(n.from, n.to)
  tree.iterate({
    enter(ref) {
      if (ref.name === 'Block') return false
      const method = ref.name === 'MethodDeclaration'
      if (
        !method &&
        ref.name !== 'FunctionDeclaration' &&
        ref.name !== 'AmbientFunctionDeclaration'
      )
        return
      const node = ref.node
      if (
        method &&
        (!sdk || node.getChild('get') || node.getChild('set') || node.getChild('Decorator'))
      )
        return
      if (
        !method &&
        sdk &&
        !node.parent?.getChild('export') &&
        !node.parent?.parent?.getChild('export')
      )
        return
      const name = node.getChild(method ? 'PropertyDefinition' : 'VariableDefinition')
      const list = node.getChild('ParamList')
      const close = list?.getChild(')')
      if (!name || !list || !close || text(name) === 'constructor') return
      const params: string[] = []
      let start = list.from + 1
      for (const end of [...list.getChildren(','), close]) {
        const param = source.slice(start, end.from).trim()
        if (param) params.push(param)
        start = end.to
      }
      const type = node.getChild('TypeAnnotation')
      const sig = { params, result: type ? text(type) : '' }
      if (method) {
        const owner = node.parent?.parent?.getChild('VariableDefinition')
        if (!owner) return
        // Use the SDK receiver for static methods and singleton objects.
        // Card, Action and BigInt instances can be arbitrary expressions.
        const receiver = node.getChild('static')
          ? text(owner)
          : text(owner) === 'Params'
            ? 'params'
            : text(owner) === 'Deck'
              ? 'deck'
              : ''
        functions.set(receiver + '.' + text(name), sig)
      } else {
        functions.set(text(name), sig)
      }
    },
  })
  return functions
}

const builtins = {
  rule: declarations(rules, assembly.parse(rules), true),
  bot: declarations(bot, assembly.parse(bot), true),
}

export type CommonFunction = { fn: string; params: string; type: string }
export function signatures(
  source: string,
  tree: Tree,
  language: Language,
  common: CommonFunction[],
): Signatures {
  if (language === 'toml') return new Map()
  const all = new Map(builtins[language])
  if (language === 'bot') {
    for (const entry of tree.topNode.getChildren('ImportDeclaration')) {
      const path = entry.getChild('String')
      if (!path || source.slice(path.from + 1, path.to - 1) !== './sdk') continue
      for (const name of entry.getChild('ImportGroup')?.getChildren('VariableName') ?? []) {
        const alias = name.nextSibling?.nextSibling
        const sig = builtins.bot.get(source.slice(name.from, name.to))
        if (sig && alias?.name === 'VariableDefinition')
          all.set(source.slice(alias.from, alias.to), sig)
      }
    }
  }
  if (common.length) {
    const shared = common.map((f) => `function ${f.fn}(${f.params}): ${f.type} {}`).join('\n')
    for (const [name, sig] of declarations(shared, assembly.parse(shared))) all.set(name, sig)
  }
  for (const [name, sig] of declarations(source, tree)) all.set(name, sig)
  return all
}

function lookup(callee: SyntaxNode, source: string, functions: Signatures) {
  const name = source.slice(callee.from, callee.to)
  if (callee.name === 'VariableName') return functions.get(name)
  if (callee.name !== 'MemberExpression') return
  const method = callee.getChild('PropertyName')
  if (!method) return
  const key = source.slice(method.from, method.to)
  if (functions.has(name)) return functions.get(name)
  return functions.get('.' + key)
}

export function signatureAt(source: string, tree: Tree, functions: Signatures, cursor: number) {
  for (let node: SyntaxNode | null = tree.resolveInner(cursor, -1); node; node = node.parent) {
    if (node.name === 'LineComment' || node.name === 'BlockComment') return
    if (node.name !== 'ArgList' || node.from >= cursor) continue
    if (node.lastChild?.name === ')' && cursor >= node.to) continue
    const callee = node.parent?.firstChild
    if (!callee) return
    const sig = lookup(callee, source, functions)
    if (!sig) return
    const active = node.getChildren(',').filter((n) => n.to <= cursor).length
    return { name: source.slice(callee.from, callee.to), ...sig, active }
  }
}
