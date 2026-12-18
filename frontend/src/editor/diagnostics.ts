import type { Tree } from '@lezer/common'

export type Issue = { line: number; column: number; message: string; file?: string }

export function position(source: string, offset: number) {
  const lines = source.slice(0, offset).split('\n')
  return { line: lines.length, column: lines[lines.length - 1].length + 1 }
}

export function offsetAt(source: string, issue: Issue) {
  const lines = source.replace(/\r\n?/g, '\n').split('\n')
  const row = Math.min(issue.line - 1, lines.length - 1)
  return (
    lines.slice(0, row).reduce((n, line) => n + line.length + 1, 0) +
    Math.min(issue.column - 1, lines[row].length)
  )
}

// This is a syntax hint only. Type checking and validation of the generated
// entry points are performed by asc on an explicit build.
export function syntaxIssue(source: string, tree: Tree): Issue | undefined {
  const cursor = tree.cursor()
  do {
    if (!cursor.type.isError) continue
    const node = cursor.node
    const parent = node.parent
    // AssemblyScript allows function decorators such as @inline. The TS
    // grammar expects a class after the decorator and inserts an empty error.
    if (
      parent?.name === 'ClassDeclaration' &&
      node.prevSibling?.name === 'Decorator' &&
      node.from === node.to
    )
      continue
    const closing: Record<string, string> = {
      ArgList: ')',
      ParamList: ')',
      ParenthesizedExpression: ')',
      Block: '}',
      ArrayExpression: ']',
      String: source[parent?.from ?? 0],
    }
    const expected = parent && closing[parent.name]
    let message = '構文エラーです。前後の記号や式を確認してください。'
    if (expected && !parent?.getChild(expected)) message = '「' + expected + '」で閉じてください。'
    else if (node.prevSibling?.name === 'Equals') message = '「=」の後に式を入力してください。'
    return { ...position(source, node.from), message }
  } while (cursor.next())
}

export class BuildError extends Error {
  issues: Issue[] = []

  constructor(
    message: string,
    readonly target: 'rule' | 'bot' | 'reference',
  ) {
    super(message)
    // Keep the original error for diagnostics outside the editable sources.
    for (const block of message.split('\n\n')) {
      const title = /^ERROR (.+)/.exec(block)
      const at = /^ +└─ in (\w+)\.ts\((\d+),(\d+)\)$/m.exec(block)
      if (title && at && +at[2] > 0 && +at[3] > 0)
        this.issues.push({ file: at[1], line: +at[2], column: +at[3], message: title[1] })
    }
  }
}
