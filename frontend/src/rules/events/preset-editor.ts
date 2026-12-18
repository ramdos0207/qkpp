// The form edits the parsed TOML, including keys it doesn't own. Re-serialize once
// per user action so changes to several references share one undo step.
export type Data = Record<string, any>
export type Provider = {
  id: string
  fn: string
  type: string
  params: string
  offset: number
}
export type Editor = {
  providers: Provider[]
  events: Record<string, string>
  files: string[]
  usedFiles: string[]
  edit: (id: string, offset: number) => void
  createFunction: (id: string, fn: string, type: string, player: boolean) => void
  commit: () => void
  set: (row: Data, key: string, value: unknown) => void
  move: (list: any[], index: number, to: number) => void
}

export function renameFile(p: Data, sources: Record<string, string>, old: string, id: string) {
  if (Object.hasOwn(sources, old)) {
    sources[id] = sources[old]
    delete sources[old]
  }
  if (p.bot?.source === old) p.bot.source = id
  for (const placement of p.rules) if (placement.id === old) placement.id = id
  for (const list of Object.values(p.events) as string[][])
    list.forEach((name, i) => {
      if (name === old) list[i] = id
    })
  for (const fn of Object.keys(p.functions)) if (p.functions[fn] === old) p.functions[fn] = id

  // Only UI bindings use "rule" as a file ID. A placement's "rule" is its title.
  function visit(value: unknown) {
    if (!value || typeof value !== 'object') return
    const row = value as Data
    if (row.rule === old) row.rule = id
    for (const child of Object.values(row)) visit(child)
  }
  for (const key of ['actions', 'displays', 'groups']) visit(p[key])
}
