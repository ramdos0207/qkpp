// Keep the original order for tied scores. Only multi-card patterns can use
// a joker, and each remember call accepts up to 2048 UTF-16 code units.
function groups(rows) {
  const result = []
  for (const [level, pattern] of rows) {
    const wild = pattern.length > 1
    const prev = result.at(-1)
    if (prev && prev.level === level && prev.wild === wild && prev.text.length + 1 + pattern.length <= 2048) {
      prev.text += ' ' + pattern
    } else {
      result.push({ level, wild, text: pattern })
    }
  }
  return result
}

// The editor and the distribution compile the same source for all five levels.
export function strategySource(name, read, books) {
  const parts = [read(name)]
  if (['prime', 'semiprime', 'composite'].includes(name)) parts.push(read('intro-numbers'))
  function table(fn, rows) {
    const calls = groups(rows).map(({ level, wild, text }) => {
      const guard = level > 1 ? 'if (level >= ' + level + ') ' : ''
      return '  ' + guard + 'remember(' + JSON.stringify(text) + (wild ? ', true)' : ')')
    })
    parts.push('function ' + fn + '(level: i32): void {\n' + calls.join('\n') + '\n}\n')
  }
  if (name === 'prime') {
    table('rememberBasics', books.basic)
    table('rememberPrimes', books.prime)
  }
  if (name === 'composite' || name === 'semiprime') table('rememberEquations', books.composite)
  if (name === 'composite') {
    // Group short recipes at build time so a turn only reads the levels in use.
    const rows = groups([...books.products].sort(([a], [b]) => a - b))
    const chunks = rows.map(({ level, text }) => JSON.stringify(level + text))
    parts.push('const productBook = [\n  ' + chunks.join(',\n  ') + '\n]\n')
  }
  return parts.join('\n')
}
