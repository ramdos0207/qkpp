// The editor, compiler tests and distribution all use the same single-file
// AssemblyScript. Preserve the order of matches, including mixed difficulty
// products. Only multi-card patterns may substitute a joker.
function remember(rows, level) {
  const calls = []
  let line = '', wild = false
  function flush() {
    if (line) calls.push('  remember(' + JSON.stringify(line) + (wild ? ', true)' : ')'))
    line = ''
  }
  for (const [difficulty, pattern] of rows) {
    if (difficulty > level) continue
    const substitute = pattern.length > 1
    if (wild !== substitute || line.length + pattern.length + 1 > 2048) flush()
    wild = substitute
    line += (line ? ' ' : '') + pattern
  }
  flush()
  return calls.join('\n')
}

export function strategySource(name, profile, source, books) {
  const common = source('strategies/' + name)
  if (name === 'minimal') return common
  const parts = [source('strategies/' + name + '/' + profile.id), common]
  const level = profile.level
  function table(fn, rows) {
    parts.push('function ' + fn + '(): void {\n' + remember(rows, level) + '\n}\n')
  }
  if (name === 'prime') {
    table('rememberBasics', books.basic)
    table('rememberPrimes', books.prime)
  }
  if (name === 'composite' || name === 'semiprime') table('rememberEquations', books.composite)
  if (name === 'composite') {
    // The first two bots can learn up to level 3 during a long game.
    let body = ''
    for (let i = level; i < 3; i++) {
      body += '  if (practice == ' + i + ') {\n' +
        remember(books.products, i).replace(/^/gm, '  ') + '\n    return\n  }\n'
    }
    parts.push('function rememberProducts(practice: i32): void {\n' + body +
      remember(books.products, Math.max(level, 3)) + '\n}\n')
  }
  return parts.join('\n')
}
