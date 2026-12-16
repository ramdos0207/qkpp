<script lang="ts">
  import { onDestroy, onMount, tick } from 'svelte'
  import { call, go, toast, route, me, dateText } from '../app'
  import {
    drafts,
    saveDraft,
    removeDraft,
    recall,
    forget,
    recoverLater,
    type Recovery,
    type Draft,
    type Maker,
  } from './drafts'
  import { openPlay } from '../play/launch'
  import Versions from './Versions.svelte'
  import RuleDiff from './RuleDiff.svelte'
  import PolicyDesign from './PolicyDesign.svelte'
  import { policies, matchingPolicy } from './policies'
  import { library, pin, type Entry } from './library'
  import LocalRules from './LocalRules.svelte'
  import Files from './Files.svelte'
  import type { Project } from './transfer'
  import { systemSource } from './system-source'
  import { findSource, sourcesFor, type Sources } from './sources'
  import { description, emptyGame, ids, install, policyText } from './composition'
  import { takeLaunch, type RecordTrial } from './launch'
  import type { Starter } from './starters'
  import PresetList from './PresetList.svelte'
  import { seating, ruleChanges, openHandsNotice } from '../play/setup'
  import {
    patterns,
    generateProgram,
    readProgram,
    describeTerm,
    describeDecision,
    startOptions,
  } from './conditions'
  import Trace from './Trace.svelte'
  import { conditionExample } from './recipes'
  import Actor from './Actor.svelte'
  import PastPlays from './PastPlays.svelte'
  import { extraDrawLabel } from '../play/draft'
  import { recipientText } from './draw-for'
  import Builder from './Builder.svelte'
  import {
    build,
    describe,
    describeSetup,
    describeRestriction,
    describeConceal,
    examples,
    moduleOf,
    type Build,
    type PartStep,
  } from './compiler'
  import {
    activeRules,
    isClassic,
    hasRule,
    maxModules,
    systemRules,
    standaloneSettings,
    presetLabel,
    type SystemRule,
    preset,
    presets,
    validateDraft,
    moduleKey,
    withModules,
    type Shared,
    type Settings,
    type Param,
    type Module,
  } from './types'
  import Rules from './Rules.svelte'
  import Parameters from './Parameters.svelte'
  import Trial, { type TrialDeal } from './Trial.svelte'
  import BotSeries from './BotSeries.svelte'
  import type { BotView, Series } from './bot-series'
  import RuleSheet from '../play/RuleSheet.svelte'
  import RecipeLink from './RecipeLink.svelte'
  import { readRecipe } from './recipe-link'
  import Comparison from './Comparison.svelte'
  import {
    firstSuite,
    initialContext,
    scenario,
    sample as makeSample,
    type Scenario,
  } from './samples'

  import { slots } from './slots'
  import Reads from './Reads.svelte'
  import { leadText } from './lead'
  import { openingText, limitText, maskText, candidates } from './table-options'
  type Catalog = 'list' | 'named'
  type Section = Catalog | 'preset' | 'code' | 'builder'
  let section: Section = $route[1] === 'named' ? 'named' : 'list'
  $: catalog = section === 'list' || section === 'named'
  $: named = section === 'named' || creating
  $: kind = named ? 'ルール' : 'プリセット'
  $: localItems = local.filter((d) => (d.project.kind !== 'preset') === named)
  $: recoveries = previous.filter((r) => (r.slot !== 'preset') === named)
  let versions: Versions
  let published: Shared | undefined
  let releaseNote = ''
  let diffOpen = false
  let lastPath = $route.slice(1).join('/')
  let dismissed = ''
  $: incoming = $route[1] === 'compose' && $route[2] === 'link' ? $route[3] || '-' : ''
  $: if (!incoming) dismissed = ''
  let request = 0
  $: existing = saved.find((r) => r.own && r.name === name.trim())
  $: revisionTitle = existing ? '第' + existing.version + '版' : ''
  $: beforePublish =
    section === 'preset' ? config : compiledModule ? standaloneSettings(compiledModule) : undefined
  $: sameSource = published && published.name === name.trim() ? published : undefined
  let trial:
    | {
        name: string
        settings: Settings
        seats: number
        entry?: Scenario
        autoStart?: boolean
        match?: RecordTrial
        bots?: BotView
        until?: number
      }
    | undefined
  let previousDeal: TrialDeal | undefined
  let series: Series[] = []
  function openBots(info: Series, bots: BotView) {
    trial = { settings: structuredClone(info.settings), seats: bots.seats, bots, name: info.name }
  }
  let carried: RecordTrial | undefined
  let parked: typeof trial
  let scrollTrial = 0
  $: paused = !!trial && parked === trial
  $: comparable =
    trial &&
    (creating || section === 'preset') &&
    testing &&
    JSON.stringify(trial.settings) === JSON.stringify(testing)
  async function pauseTrial(row?: Scenario, players = 2) {
    if (!trial) return
    if (row) {
      const classic = isClassic(trial.settings)
      const current = classic ? classicSuite : primeSuite
      const reuse = current.players === players && current.scenarios.length < 12
      if (
        !reuse &&
        !window.confirm(
          '人数が違うか、すでに12件あります。編集中の比較用の局面を、この手だけの組に入れ替えますか？　保存済みの組は残ります。',
        )
      )
        return
      const next = {
        name: reuse ? current.name : '',
        players,
        scenarios: [...(reuse ? current.scenarios : []), structuredClone(row)],
      }
      if (classic) classicSuite = next
      else primeSuite = next
      toast('局面比較の' + next.scenarios.length + '件目に追加しました。')
    }
    scrollTrial = window.scrollY
    parked = trial
    await tick()
    if (row) comparison?.reveal()
    else window.scrollTo(0, 0)
  }
  async function resumeTrial() {
    parked = undefined
    await tick()
    window.scrollTo(0, scrollTrial)
  }
  let comparison: Comparison | undefined
  let primeSuite = firstSuite()
  let classicSuite = firstSuite(true)
  let saved: Shared[] = []
  let loading = true
  let busy = false
  let failure = ''
  let search = ''
  let config: Settings = preset()
  let sources: Sources = {}
  let codeEditing = ''
  let builderEditing = ''
  let replaces: SystemRule | undefined
  let inPreset = false
  let loadedFromPlay = false
  let saveHeading: HTMLElement
  $: editable = new Set(config.modules.filter((m) => findSource(m, sources, saved)).map(moduleKey))
  $: replacement =
    section === 'code' ? replaces : section === 'builder' ? program.replaces : undefined
  $: editing = section === 'code' ? codeEditing : section === 'builder' ? builderEditing : ''
  $: original = config.modules.find((m) => moduleKey(m) === editing)

  let name = ''
  let currentPreset: { name: string; published?: Shared; releaseNote: string } | undefined
  let visualExample = 0
  let program = structuredClone(patterns[0].program)
  let context = initialContext()
  let seatCount = 2
  $: deal = seating(config, seatCount, [], 16)
  $: changes = ruleChanges(preset(config.preset), config)
  let local: Draft[] = []
  let sample = 'KJQJ'
  let field = ''
  let params: Param[] = []
  let source = ''
  let rawPolicy = false
  $: designer =
    section === 'code' && !rawPolicy ? matchingPolicy(replaces, source, params) : undefined
  let result: Build | undefined
  let compiled = ''
  let confirm = ''
  let selected = -1
  let own = false
  let dest = ''
  $: local = drafts($me.id)
  $: updating = local.some((d) => d.name === name.trim())
  $: creating = section === 'code' || section === 'builder'
  $: embedded = creating && (inPreset || !!original)
  $: generated = generateProgram(program)
  $: activeSource = section === 'builder' ? generated.source : source
  $: activeParams = section === 'builder' ? generated.params : params
  $: declaration = { play: sample, field, expect: '', ...context }
  $: fingerprint = JSON.stringify([activeSource, activeParams, declaration, replacement])
  $: valid = !!result && compiled === fingerprint
  $: compiledModule =
    valid && result ? moduleOf(name.trim() || '試し判定', activeParams, result) : undefined
  $: testing = creating
    ? compiledModule
      ? embedded
        ? incorporate(config, compiledModule, editing)
        : standaloneSettings(compiledModule)
      : undefined
    : config
  function isRule(r: Shared) {
    return !!r.source && r.settings.modules.length === 1
  }
  $: shared = saved.filter((r) => isRule(r) === named)
  $: rows = shared.filter(
    (r) =>
      (!own || r.own) &&
      [
        r.name,
        r.author,
        r.summary,
        presetLabel(r.settings),
        ...activeRules(r.settings).map((id) => systemRules[id].name),
        ...r.settings.modules.map((m) => m.name),
      ]
        .join(' ')
        .toLowerCase()
        .includes(search.trim().toLowerCase()),
  )
  onMount(() => {
    const launch = takeLaunch()
    if (launch) {
      carried = launch.match
      config = launch.settings
      seatCount = launch.seats
      show('preset')
      name = launch.title
      if (launch.mode === 'trial') preview()
      else if (launch.sample) {
        const suite = {
          name: '',
          players: launch.seats,
          scenarios: Array.isArray(launch.sample) ? launch.sample : [launch.sample],
        }
        if (isClassic(config)) classicSuite = suite
        else primeSuite = suite
        loadedFromPlay = true
        void tick().then(() => comparison?.reveal())
      }
    }
    if (!launch && $route[1] === 'compose') fromPath($route[2])
    void refresh(['compose', 'named'].includes($route[1]) ? undefined : $route[1])
  })

  $: if ($route[0] === 'rules' && !busy && lastPath !== $route.slice(1).join('/')) {
    lastPath = $route.slice(1).join('/')
    if ($route[1] === 'compose') {
      fromPath($route[2])
    } else if (!$route[1] || $route[1] === 'named') {
      show($route[1] === 'named' ? 'named' : 'list')
    } else if (published?.id !== $route[1]) void refresh($route[1])
  }
  async function refresh(id?: string) {
    const serial = ++request
    loading = true
    failure = ''
    try {
      const list = await call<Shared[]>('rules.list')
      if (serial !== request) return
      saved = list
      if (id && $route[1] === id) {
        const item = saved.find((x) => x.id === id) ?? (await call<Shared>('rules.get', { id }))
        if (serial === request && $route[1] === id) edit(item)
      }
    } catch (e) {
      if (serial === request) failure = (e as Error).message
    } finally {
      if (serial === request) loading = false
    }
  }
  function show(next: Section) {
    if (busy) return
    // The preset settings stay in config while a single rule is open.
    if (section === 'preset') currentPreset = { name, published, releaseNote }
    if (section !== next) {
      published = undefined
      releaseNote = ''
      diffOpen = false
    }
    section = next
    failure = ''
    confirm = ''
    if (next === 'code') rawPolicy = false
    if (next === 'list' || next === 'named') {
      local = drafts($me.id)
      if (named !== (next === 'named')) {
        search = ''
        own = false
      }
    }
  }
  function browse(next: Catalog) {
    if (busy) return
    show(next)
    go(next === 'named' ? '/rules/named' : '/rules')
    window.scrollTo(0, 0)
  }
  function returnToPreset() {
    show('preset')
    name = currentPreset?.name ?? ''
    published = currentPreset?.published
    releaseNote = currentPreset?.releaseNote ?? ''
    window.scrollTo(0, 0)
  }
  function newRule(method: 'code' | 'builder' | 'policy') {
    inPreset = false
    result = undefined
    if (method === 'policy') createPolicy('penalty')
    else {
      show(method)
      if (method === 'builder') usePattern(0)
      else applyExample(0)
    }
  }
  function usePattern(i: number) {
    const item = patterns[i]
    builderEditing = ''
    visualExample = i
    program = structuredClone(item.program)
    context = initialContext(program.setup & 4 ? 4 : 2)
    if (program.limits?.[0]?.subject === 'hand') context.hand = 11
    context.all = item.name === '全出しでは合成数も許可'
    if (program.extra?.who === 'last') {
      context.hand = 4
      context.history = [{ text: '2', seat: 1, clear: true, revolution: false }]
    }
    const topic = program.branches[0].terms[0].topic
    if (topic === 'priorSuitRun')
      context.history = [
        { text: '3h', seat: 0, clear: false, revolution: false },
        { text: '5h', seat: 1, clear: false, revolution: false },
      ]
    if (topic === 'free' && program.branches[0].terms.some((t) => t.topic === 'priorRepeat'))
      context.history = [{ text: '57', seat: 1, clear: true, revolution: false }]
    if (topic === 'priorHas')
      context.history = [{ text: 'J', seat: 1, clear: true, revolution: false }]
    name = item.name
    sample = item.sample
    field = item.field
    failure = ''
  }
  function convertToCode() {
    if (busy || generated.error) return
    show('code')
    codeEditing = builderEditing
    replaces = program.replaces
    source = generated.text
    params = structuredClone(generated.params)
    selected = -1
    result = undefined
  }
  function exportProject(): Project {
    if (!testing) throw new Error('先にルールを判定してください。')
    const settings = testing
    const available = sourcesFor(settings, sources, saved)
    if (creating && compiledModule) {
      available[moduleKey(compiledModule)] = {
        source: activeSource,
        params: activeParams,
        sample,
        field,
        replaces: replacement,
      }
    }
    return {
      name: name.trim(),
      seats: creating ? (result && result.setup & 4 ? 4 : context.players) : seatCount,
      settings,
      sources: available,
      suite: isClassic(settings) ? classicSuite : primeSuite,
    }
  }
  function importProject(item: Project) {
    editedHere = true
    show('preset')
    config = item.settings
    seatCount = item.seats
    sources = item.sources
    name = item.name
    loadedFromPlay = false
    codeEditing = ''
    builderEditing = ''
    inPreset = false
    if (isClassic(config)) classicSuite = item.suite ?? firstSuite(true)
    else primeSuite = item.suite ?? firstSuite()
    window.scrollTo(0, 0)
    toast('プリセットを開きました。手元に残すには下書き保存を使えます。')
  }
  const author = $me.id
  const slotLabels = { preset: 'プリセット', builder: '条件', code: 'コード', policy: '設定' }
  let previous = recall(author)
  let recoveryFailed = false
  let scheduled = 0
  let pendingRecovery: Recovery | undefined
  let lastEditor: Recovery['slot'] | '' = ''
  let captureNewPreset = false
  let editedHere = false
  $: earlier = previous.find((r) => r.slot === 'preset')
  let signature = ''
  function presetProject() {
    return {
      kind: 'preset' as const,
      settings: config,
      sources: sourcesFor(config, sources, saved),
      seats: seatCount,
      suite: isClassic(config) ? classicSuite : primeSuite,
    }
  }
  function snapshot(): Draft {
    const project: Draft['project'] =
      section === 'preset'
        ? presetProject()
        : section === 'builder'
          ? { kind: 'builder', program, sample, field }
          : { kind: 'code', editor: { source, params, sample, field, replaces } }
    return { name: name.trim(), at: Date.now(), project, context: creating ? context : undefined }
  }
  function flushRecovery() {
    clearTimeout(scheduled)
    if (!pendingRecovery) return
    const savedCopy = recoverLater(author, pendingRecovery)
    recoveryFailed = !savedCopy
    if (savedCopy) previous = recall(author)
    pendingRecovery = undefined
  }
  function trackEditor(slot: Recovery['slot'] | '', revision: string) {
    if (lastEditor !== slot) {
      flushRecovery()
      lastEditor = slot
      if (slot !== 'preset' || !captureNewPreset) {
        signature = revision
        return
      }
    }
    if (!slot || !author || (revision === signature && !captureNewPreset)) return
    captureNewPreset = false
    editedHere = true
    signature = revision
    pendingRecovery = {
      slot,
      draft: snapshot(),
      base: embedded ? presetProject() : undefined,
      label: embedded ? currentPreset?.name : undefined,
      editing: editing || undefined,
    }
    clearTimeout(scheduled)
    scheduled = window.setTimeout(flushRecovery, 600)
  }
  $: trackEditor(
    section === 'preset'
      ? 'preset'
      : section === 'builder'
        ? 'builder'
        : section === 'code'
          ? designer
            ? 'policy'
            : 'code'
          : '',
    section === 'preset'
      ? JSON.stringify([name, config, seatCount, isClassic(config) ? classicSuite : primeSuite])
      : creating
        ? JSON.stringify([
            name,
            program,
            activeSource,
            activeParams,
            context,
            sample,
            field,
            replacement,
            embedded,
            editing,
          ])
        : '',
  )
  onDestroy(flushRecovery)
  function recover(entry: Recovery) {
    if (busy) return
    editedHere = true
    if (entry.base) resume({ name: entry.label ?? '', project: entry.base, at: entry.draft.at })
    resume(entry.draft)
    inPreset = !!entry.base
    if (entry.slot === 'builder') builderEditing = entry.editing ?? ''
    if (entry.slot === 'code' || entry.slot === 'policy') codeEditing = entry.editing ?? ''
    window.scrollTo(0, 0)
  }
  function eraseRecovery(entry: Recovery) {
    if (forget(author, entry.slot)) previous = recall(author)
    else toast('自動保存を消せません。端末の保存設定を確認してください。', true)
  }
  function useInLobby() {
    pendingRecovery = { slot: 'preset', draft: snapshot() }
    flushRecovery()
    openPlay(config, name, deal.seats)
  }
  $: pinned = new Map($library.map((e) => [moduleKey(e.rule), e]))
  $: toStore = (creating ? (compiledModule ? [compiledModule] : []) : config.modules).filter(
    (m) =>
      !pinned.has(moduleKey(m)) ||
      (!pinned.get(moduleKey(m))?.maker && (creating || findSource(m, sources, saved))),
  )
  function saveRules(modules: Module[], fromEditor: boolean) {
    try {
      pin(
        modules.map((rule) => ({
          rule,
          maker: fromEditor
            ? {
                source: activeSource,
                params: activeParams,
                sample,
                field,
                replaces: replacement,
              }
            : findSource(rule, sources, saved),
        })),
      )
      toast('この端末の「手元のルール」に保存しました。')
    } catch (e) {
      toast((e as Error).message, true)
    }
  }
  function takeStored(rows: Entry[]) {
    const next = { ...sources }
    for (const row of rows) if (row.maker) next[moduleKey(row.rule)] = structuredClone(row.maker)
    sources = next
  }
  function editStored(row: Entry) {
    if (!row.maker) return
    inPreset = false
    loadMaker(structuredClone(row.maker), row.rule.name)
  }
  function includeStored(row: Entry) {
    takeStored([row])
    combine(row.rule)
  }
  function tryStored(row: Entry) {
    const m = row.rule
    const settings = standaloneSettings(m)
    const team = row.maker && readProgram(row.maker.source)?.setup
    trial = { name: m.name, settings, seats: team && team & 4 ? 4 : 2 }
  }
  function keep() {
    if (!name.trim()) {
      failure = '下書きに名前を付けてください。'
      return
    }
    try {
      saveDraft($me.id, snapshot())
      flushRecovery()
      const copy = previous.find((r) => r.slot === lastEditor && r.draft.name === name.trim())
      if (copy && !copy.base) eraseRecovery(copy)
      local = drafts($me.id)
      failure = ''
      toast('この端末に下書きを保存しました。')
    } catch (e) {
      failure = (e as Error).message
    }
  }
  function resume(d: Draft) {
    const project = structuredClone(d.project)
    show(project.kind)
    inPreset = false
    window.scrollTo(0, 0)
    name = d.name
    if (project.kind !== 'preset') context = structuredClone(d.context ?? initialContext())
    if (project.kind === 'preset') {
      sources = { ...sources, ...project.sources }
      config = project.settings
      seatCount = project.seats ?? 2
      if (project.suite) {
        if (isClassic(config)) classicSuite = project.suite
        else primeSuite = project.suite
      }
    } else if (project.kind === 'builder') {
      builderEditing = ''
      program = project.program
      sample = project.sample
      field = project.field
      visualExample = -1
    } else {
      codeEditing = ''
      replaces = project.editor.replaces
      source = project.editor.source
      params = project.editor.params
      sample = project.editor.sample
      field = project.editor.field
      selected = -1
      result = undefined
    }
  }
  function discard(d: Draft) {
    try {
      removeDraft($me.id, d)
      local = drafts($me.id)
      confirm = ''
    } catch (e) {
      failure = (e as Error).message
    }
  }
  function incorporate(current: Settings, m: Module, edited: string) {
    const slot = current.modules.findIndex((x) => moduleKey(x) === edited)
    if (slot >= 0 && current.modules[slot].replaces === m.replaces) {
      return withModules(
        current,
        current.modules.map((x, i) => (i === slot ? m : x)),
      )
    }
    const settings =
      slot >= 0
        ? withModules(
            current,
            current.modules.filter((_, i) => i !== slot),
          )
        : current
    return install(settings, m)
  }
  function combine(m: Module) {
    const key = moduleKey(m)
    if (config.modules.some((item) => moduleKey(item) === key && key !== editing)) {
      returnToPreset()
      toast('同じルールが設定済みです。')
      return
    }
    const next = currentPreset
      ? incorporate(config, structuredClone(m), editing)
      : standaloneSettings(structuredClone(m))
    if (next.modules.length > maxModules) {
      failure = '自作ルールは' + maxModules + '件までです。1件外してから追加してください。'
      return
    }
    if (creating && result) {
      if (result.setup & 4) seatCount = 4
      sources = {
        ...sources,
        [key]: structuredClone({
          source: activeSource,
          params: activeParams,
          sample,
          field,
          replaces: replacement,
        }),
      }
      if (section === 'code') codeEditing = key
      if (section === 'builder') builderEditing = key
    }
    config = next
    captureNewPreset = true
    returnToPreset()
    toast(
      m.replaces
        ? systemRules[m.replaces].name + 'を差し替えました。'
        : '編集中のプリセットに反映しました。',
    )
  }
  function fromPath(value: string) {
    if (value === 'link') {
      dismissed = ''
      return
    }
    startGame(Object.hasOwn(presets, value) ? (value as keyof typeof presets) : undefined)
  }
  function startGame(base?: keyof typeof presets) {
    show('preset')
    config = base ? preset(base) : emptyGame()
    name = base ? presets[base] : ''
    seatCount = 2
    loadedFromPlay = false
    window.scrollTo(0, 0)
  }
  function editRule(step: PartStep, row: Scenario, players: number) {
    if (step.module != null) editModule(config.modules[step.module])
    else if (step.id) customize(step.id)
    const { play, field: previous, expect, ...rest } = row
    sample = play
    field = previous
    context = { ...rest, players }
  }
  function createPolicy(id: SystemRule) {
    const part = policies[id]
    if (!part || busy) return
    show('code')
    replaces = id
    codeEditing = ''
    source = part.source
    params = structuredClone(part.params)
    name = part.name
    sample = part.sample
    field = ''
    selected = -1
    context = initialContext(seatCount)
    result = undefined
    window.scrollTo(0, 0)
  }
  function customize(id: SystemRule, visual = false) {
    if (section === 'preset' || section === 'named') inPreset = section === 'preset'
    if (visual && policies[id]) return createPolicy(id)
    const example = visual && conditionExample(id)
    if (example) {
      show('builder')
      program = example.program
      name = example.name
      sample = example.sample
      field = example.field
      visualExample = -1
      result = undefined
      builderEditing = ''
      context = initialContext(seatCount)
      window.scrollTo(0, 0)
      return
    }
    const { source, params, test } = systemSource(config, id)
    const openingField =
      (
        { sameCount: '5', numberOrder: '43', classicOrder: '4', spade3: 'X' } as Partial<
          Record<SystemRule, string>
        >
      )[id] || ''
    loadMaker(
      { source, params, sample: test, field: openingField, replaces: id },
      systemRules[id].name + 'の変更',
    )
  }
  function editModule(m: Module) {
    const data = findSource(m, sources, saved)
    if (!data) return
    inPreset = true
    loadMaker(structuredClone(data), m.name, moduleKey(m))
  }
  function loadMaker(maker: Maker, label: string, key = '') {
    const decoded = readProgram(maker.source)
    if (decoded && decoded.replaces === maker.replaces) {
      show('builder')
      builderEditing = key
      program = decoded
      visualExample = -1
    } else {
      show('code')
      codeEditing = key
      source = maker.source
      params = maker.params
      replaces = maker.replaces
      selected = -1
    }
    name = label
    result = undefined
    context = initialContext(seatCount)
    sample = maker.sample
    field = maker.field
    window.scrollTo(0, 0)
  }
  function startExample(item: Starter, play: boolean) {
    const settings = structuredClone(item.settings)
    if (play) {
      trial = { name: item.name, settings, seats: item.seats, autoStart: true }
      return
    }
    show('preset')
    config = settings
    window.scrollTo(0, 0)
    seatCount = item.seats
    name = item.name
    const suite = {
      name: item.name,
      players: item.seats,
      scenarios: item.examples.map(([play, field, expect]) => ({
        ...scenario(play, field),
        expect,
      })),
    }
    if (isClassic(settings)) classicSuite = suite
    else primeSuite = suite
  }
  function applyExample(i: number) {
    codeEditing = ''
    replaces = undefined
    selected = i
    const example = structuredClone(examples[i])
    name = example.name
    source = example.source
    params = example.params
    sample = example.test
    field = i === 4 ? '47' : ''
    context = initialContext(example.name.startsWith('2対2') ? 4 : 2)
    result = undefined
    failure = ''
  }
  function edit(r: Shared) {
    if (isRule(r)) {
      inPreset = false
      const decoded = readProgram(r.source)
      if (decoded && decoded.replaces === r.settings.modules[0].replaces) {
        show('builder')
        builderEditing = ''
        program = decoded
        visualExample = -1
        sample = decoded.replaces ? systemSource(r.settings, decoded.replaces).test : 'QK'
        field = ''
        context = initialContext(decoded.setup & 4 ? 4 : 2)
      } else {
        show('code')
        codeEditing = ''
        replaces = r.settings.modules[0].replaces
        source = r.source
        params = structuredClone(r.settings.modules[0].params)
        sample = replaces ? systemSource(r.settings, replaces).test : 'QK'
        field = ''
        context = initialContext()
        selected = -1
      }
      result = undefined
    } else {
      show('preset')
      config = structuredClone(r.settings)
      seatCount = 2
    }
    name = r.name
    published = r
    releaseNote = ''
    window.scrollTo(0, 0)
  }
  function openVersion(r: Shared) {
    if (busy) return
    edit(r)
    go('/rules/' + r.id)
  }
  async function test() {
    busy = true
    failure = ''
    result = undefined
    const key = fingerprint
    try {
      result = await build(
        activeSource,
        activeParams,
        makeSample(
          declaration,
          standaloneSettings({
            name: '試し判定',
            params: activeParams,
            hash: '',
            wasm: '',
            replaces: replacement,
          }),
        ),
        context.players,
        replacement,
      )
      compiled = key
      primeSuite.players = result.setup & 4 ? 4 : context.players
    } catch (e) {
      failure = (e as Error).message
    } finally {
      busy = false
    }
  }
  function tryPosition(row: Scenario, players: number) {
    if (!testing || busy) return
    const invalid = validateDraft(testing)
    if (invalid) {
      failure = invalid
      return
    }
    trial = {
      name,
      settings: structuredClone(testing),
      seats: players,
      entry: structuredClone(row),
    }
  }
  function compareRecord(until: number) {
    if (!carried || !testing || busy) return
    failure = validateDraft(testing)
    if (failure) return
    trial = {
      name,
      settings: structuredClone(testing),
      seats: carried.initial.hands.length,
      match: carried,
      until,
    }
  }
  function preview(item?: Shared) {
    if (busy) return
    const code = !item && (section === 'code' || section === 'builder')
    const settings = item?.settings ?? testing
    if (!settings) return
    const error = validateDraft(settings)
    if (error) {
      failure = error
      return
    }
    failure = ''
    trial = {
      name: item?.name ?? name,
      settings: structuredClone(settings),
      seats:
        code && result && result.setup & 4
          ? 4
          : code
            ? context.players
            : item
              ? seating(settings, 2, [], 16).seats
              : deal.seats,
    }
  }
  async function save() {
    if (!name.trim()) {
      failure = '名前を入力してください。'
      return
    }
    if (creating && !valid) {
      failure = '公開前にビルドして判定を確認してください。'
      return
    }
    if (section === 'preset' && validateDraft(config)) {
      failure = validateDraft(config)
      return
    }
    busy = true
    failure = ''
    try {
      const settings =
        section === 'preset'
          ? config
          : standaloneSettings(moduleOf(name.trim(), activeParams, result!))
      const { id } = await call<{ id: string }>('rules.save', {
        settings,
        name: name.trim(),
        source: creating ? activeSource : '',
        previous: existing?.id ?? '',
        summary: releaseNote.trim(),
      })
      dest = id
      toast('公開しました。待合室のルールから選べます。')
      busy = false
      browse(creating ? 'named' : 'list')
      own = false
      search = ''
      await refresh()
    } catch (e) {
      failure = (e as Error).message
    } finally {
      busy = false
    }
  }
  async function remove(id: string) {
    busy = true
    try {
      await call('rules.delete', { id, latest: id })
      confirm = ''
      await refresh()
    } catch (e) {
      failure = (e as Error).message
    } finally {
      busy = false
    }
  }
  async function copy(id: string) {
    try {
      await navigator.clipboard.writeText(location.origin + location.pathname + '#/rules/' + id)
      toast('リンクをコピーしました。')
    } catch {
      failure = 'リンクをコピーできません。名前のリンクからURLをコピーしてください。'
    }
  }
</script>

<svelte:window on:pagehide={flushRecovery} />
<Versions
  bind:this={versions}
  {copy}
  edit={openVersion}
  trial={preview}
  refreshed={() => refresh()}
/>

{#if trial}
  {#key trial}
    <Trial
      {...trial}
      bind:previousDeal
      {paused}
      addCase={comparable ? pauseTrial : undefined}
      close={() => pauseTrial()}
    />
  {/key}
{/if}
{#if !trial || paused}
  <div class="page">
    <div class="spread">
      <h1>名前付きルール</h1>
      <a href="#/presets">TOMLプリセットを編集・試し対局</a>
      <div class="row files">
        <Files
          disabled={busy}
          editing={creating || section === 'preset'}
          current={testing && (creating || section === 'preset') ? exportProject : undefined}
          load={importProject}
          preview={({ name, settings, seats }) => (trial = { name, settings, seats })}
        />
        <a href="#/play">ロビーへ</a>
      </div>
    </div>
    {#if incoming && dismissed !== incoming}
      <section class="stack panel">
        <div class="spread">
          <h2>届いた構成リンク</h2>
          <button class="link" on:click={() => (dismissed = incoming)}>閉じる</button>
        </div>
        {#await readRecipe(incoming)}
          <p role="status">構成を確認しています…</p>
        {:then item}
          <p>{item.seats}人 ・ {description(item.settings)}</p>
          {#if item.settings.openHands}<strong>{openHandsNotice(item.settings)}</strong>{/if}
          <small>
            {[
              ...activeRules(item.settings).map((id) => systemRules[id].name),
              ...item.settings.modules.map((m) => m.name),
            ].join('、') || '空のゲーム'}
          </small>
          <RuleSheet settings={item.settings} />
          <div class="row">
            <button
              disabled={busy}
              on:click={() => {
                dismissed = incoming
                importProject(item)
              }}
            >
              この構成を開く
            </button>
            <button
              disabled={busy}
              on:click={() =>
                (trial = { name: '届いた構成', settings: item.settings, seats: item.seats })}
            >
              このまま試し対局
            </button>
          </div>
          {#if section === 'preset'}<small>
              開くと編集中の構成が置き換わります。必要なら先に下書きを保存してください。
            </small>{/if}
        {:catch error}
          <p class="error" role="alert">{error.message}</p>
        {/await}
      </section>
    {/if}
    {#if trial && paused}
      <div class="panel spread">
        <div>
          <strong>試し対局を中断中　{trial.name || presetLabel(trial.settings)}</strong>
          <p class="muted">
            開始時のルールで再開します。別の試し対局を始めるか、ルール画面を離れると終了します。
          </p>
        </div>
        <div class="row">
          <button disabled={busy} on:click={resumeTrial}>試し対局を再開</button>
          <button
            class="link"
            on:click={() => {
              parked = trial = undefined
            }}
          >
            中断した対局を終了
          </button>
        </div>
      </div>
    {/if}
    <nav class="tabs" aria-label="名前付きルール">
      <button
        class:active={!named}
        aria-pressed={!named}
        disabled={busy}
        on:click={() => browse('list')}
      >
        プリセット
      </button>
      <button
        class:active={named}
        aria-pressed={named}
        disabled={busy}
        on:click={() => browse('named')}
      >
        ルール
      </button>
    </nav>
    {#if recoveryFailed}
      <small class="error" role="status">
        このタブに自動保存できません。ファイルか下書きに保存してください。
      </small>
    {/if}
    {#if catalog}
      {#if named}
        <section class="stack">
          <div class="spread">
            <h2>ルールを作る</h2>
            <button class="primary" on:click={() => newRule('code')}>AssemblyScriptで書く</button>
          </div>
          <p>
            公式ルールも自作ルールも、すべてAssemblyScriptで書けます。条件や設定を選んでコードを生成し、あとから直接編集することもできます。
          </p>
          <div class="row">
            <button on:click={() => newRule('builder')}>条件で作る</button>
            <small class="muted">出す札や場に応じて、判定や効果を決める</small>
          </div>
          <div class="row">
            <button on:click={() => newRule('policy')}>設定で作る</button>
            <small class="muted">配札や進行、組の作り方をひな形から変える</small>
          </div>
          <label class="field official-code">
            公式ルールのコードを開く
            <select on:change={(e) => customize(e.currentTarget.value as SystemRule)}>
              <option value="" selected disabled>編集するルールを選ぶ</option>
              {#each ids as id}
                <option value={id}>{systemRules[id].name}</option>
              {/each}
            </select>
          </label>
          {#if currentPreset}
            <div class="row">
              <small>追加先　{currentPreset.name || '名前なし'}</small>
              <button class="link" on:click={returnToPreset}>編集中のプリセットに戻る</button>
            </div>
          {/if}
        </section>
        {#if $library.length}
          <details>
            <summary>手元のルール　{$library.length}件</summary>
            <LocalRules edit={editStored} combine={includeStored} tryRule={tryStored} />
          </details>
        {/if}
      {:else}
        <PresetList {startExample} />
      {/if}
      {#if recoveries.length}
        <section class="stack">
          <h2>編集中の{kind}</h2>
          <small class="muted">このブラウザタブを閉じるまで自動保存されます。</small>
          {#each recoveries as row}
            <div class="spread">
              <div>
                <b>{row.draft.name || '名前なし'}</b>　<small class="muted">
                  {slotLabels[row.slot]} ・ {dateText(row.draft.at)}
                </small>
              </div>
              <div class="row">
                <button on:click={() => recover(row)}>続きを編集</button>
                <button class="link" on:click={() => eraseRecovery(row)}>自動保存を消す</button>
              </div>
            </div>
          {/each}
        </section>
      {/if}
      {#if localItems.length}
        <section class="stack">
          <h2>下書きの{kind}</h2>
          {#each localItems as d}
            <article>
              <div class="spread">
                <div>
                  <b>{d.name}</b>　<small class="muted">{dateText(d.at)}</small>
                </div>
                <div class="row">
                  <button on:click={() => resume(d)}>編集を再開</button>
                  {#if confirm === d.name}
                    <button class="danger" on:click={() => discard(d)}>削除を確定</button>
                    <button on:click={() => (confirm = '')}>キャンセル</button>
                  {:else}
                    <button on:click={() => (confirm = d.name)}>削除</button>
                  {/if}
                </div>
              </div>
            </article>
          {/each}
        </section>
      {/if}
      <section class="stack">
        <h2>みんなの{kind}</h2>
        {#if shared.length}
          <div class="spread">
            <input
              class="search"
              type="search"
              aria-label={kind + 'を検索'}
              placeholder="名前・作者・ルールで検索"
              bind:value={search}
            />
            <label class="check"><input type="checkbox" bind:checked={own} />自分の作品</label>
          </div>
        {/if}
        {#if loading}
          <p class="muted">{kind}を読み込んでいます。</p>
        {:else if failure}
          <div class="row">
            <p class="error" role="alert">{failure}</p>
            <button on:click={() => refresh()}>再読み込み</button>
          </div>
        {:else if !rows.length}
          <p class="muted">
            {shared.length
              ? '条件に合う作品がありません。'
              : '公開された' + kind + 'はまだありません。'}
          </p>
        {:else}
          <div aria-live="polite">
            {#each rows as r (r.id)}
              {@const canPin = r.settings.modules.some((m) => !pinned.has(moduleKey(m)))}
              <article class:recent={r.id === dest}>
                <div class="spread">
                  <h3><a href={'#/rules/' + r.id}>{r.name}</a></h3>
                  <small class="muted">{r.author}</small>
                </div>
                {#if r.summary}<p>{r.summary}</p>{/if}
                <div class="spread">
                  {#if named}
                    {@const m = r.settings.modules[0]}
                    <p>
                      {m.replaces ? systemRules[m.replaces].name + 'の差し替え' : '追加ルール'}{m
                        .params.length
                        ? ' ・ ' + m.params.map((p) => p.description).join('、')
                        : ''}
                    </p>
                  {:else}
                    <p>{presetLabel(r.settings)} / {description(r.settings)}</p>
                  {/if}
                  <small class="muted">
                    第{r.version || 1}版{r.at ? ' ・ ' + dateText(r.at) : ''}
                  </small>
                </div>
                {#if !named && r.settings.modules.length}
                  <small class="muted">{r.settings.modules.map((m) => m.name).join('、')}</small>
                {/if}
                <div class="row">
                  <button on:click={() => openVersion(r)}>{kind}を開く</button>
                  {#if named}
                    <button on:click={() => combine(r.settings.modules[0])}>
                      プリセットに追加
                    </button>
                  {/if}
                  <button disabled={busy} on:click={() => preview(r)}>試し対局</button>
                  <button on:click={() => copy(r.id)}>リンクをコピー</button>
                </div>
                {#if r.own || r.versions > 1 || canPin}
                  <details>
                    <summary>その他の操作</summary>
                    <div class="row">
                      {#if canPin}
                        <button on:click={() => saveRules(r.settings.modules, false)}>
                          ルールを手元に保存
                        </button>
                      {/if}
                      {#if r.versions > 1}
                        <button on:click={() => versions.open(r)}>公開履歴　{r.versions}版</button>
                      {/if}
                      {#if r.own}
                        {#if confirm === r.id}
                          <small class="error">
                            公開中の全版を削除します。対局記録は残ります。
                          </small>
                          <button disabled={busy} class="danger" on:click={() => remove(r.id)}>
                            削除を確定
                          </button>
                          <button on:click={() => (confirm = '')}>キャンセル</button>
                        {:else}
                          <button on:click={() => (confirm = r.id)}>削除</button>
                        {/if}
                      {/if}
                    </div>
                  </details>
                {/if}
              </article>
            {/each}
          </div>
        {/if}
      </section>
    {:else}
      <div class="spread">
        <h2>{kind}を編集</h2>
        <div class="row">
          {#if creating && currentPreset}
            <button class="link" disabled={busy} on:click={returnToPreset}>
              編集中のプリセットに戻る
            </button>
          {/if}
          <button class="link" disabled={busy} on:click={() => browse(named ? 'named' : 'list')}>
            {kind}一覧へ戻る
          </button>
        </div>
      </div>
      <div class="layout">
        <div class="stack">
          <label class="field">
            {kind}名<input maxlength="40" bind:value={name} />
          </label>
          {#if sameSource}
            {@const item = sameSource}
            <div class="panel stack origin">
              <div class="spread">
                <b>
                  {item.name} ・ 第{item.version || 1}版{item.latest && item.id !== item.latest
                    ? '（旧版）'
                    : ''}
                </b>
                <small>{item.author}</small>
              </div>
              {#if item.summary}<p>{item.summary}</p>{/if}
              <div class="row">
                {#if item.versions > 1}<button class="link" on:click={() => versions.open(item)}>
                    公開履歴・最新版との比較
                  </button>{/if}
                <button class="link" on:click={() => copy(item.id)}>この版のリンクをコピー</button>
                <button class="link" on:click={() => preview(item)}>公開した内容で試し対局</button>
              </div>
            </div>
          {/if}
          {#if section === 'preset'}
            {#if $route[1] === 'compose' && earlier && !editedHere}
              <div class="row">
                <small class="muted">このタブの自動保存</small>
                <button class="link" on:click={() => earlier && recover(earlier!)}>
                  「{earlier.draft.name || '名前なし'}」の続きを編集
                </button>
              </div>
            {/if}
            <div class="row actions">
              <button
                class="primary"
                disabled={busy || !!validateDraft(config)}
                on:click={() => preview()}
              >
                配って試す
              </button>
              <button disabled={busy || !!validateDraft(config)} on:click={useInLobby}>
                プレイで使う
              </button>
              <button
                class="link"
                aria-label="局面を並べて判定する"
                on:click={() => comparison?.reveal()}
              >
                <span class="full">局面を並べて判定する</span><span class="short">判定</span>
              </button>
              <button
                class="link"
                aria-label="保存と公開"
                on:click={() => saveHeading?.scrollIntoView({ block: 'start' })}
              >
                <span class="full">保存と公開</span><span class="short">保存</span>
              </button>
            </div>
            {#if loadedFromPlay}
              <div class="row panel">
                <strong>局面を取り込みました</strong><button on:click={() => comparison?.reveal()}>
                  この手を確認
                </button>
              </div>
            {/if}
            {#if carried}
              <section class="stack panel">
                <div class="spread">
                  <h2>
                    持ち込んだ本譜　{carried.initial.hands.length}人・{carried.steps.length}手
                  </h2>
                  <button
                    class="link"
                    on:click={() => {
                      carried = undefined
                      if (parked?.match) parked = trial = undefined
                    }}
                  >
                    本譜を外す
                  </button>
                </div>
                <p>
                  下でルールを変更すると、同じ最初の手札、山札、先手で本譜をたどれます。配札や前局の順位による変更は試しません。
                </p>
                <div class="row">
                  <button
                    class="primary"
                    disabled={busy}
                    on:click={() => compareRecord(carried!.steps.length)}
                  >
                    最初に違いが出るまで進める
                  </button>
                  {#if carried.cursor > 0 && carried.cursor < carried.steps.length}
                    <button disabled={busy} on:click={() => compareRecord(carried!.cursor)}>
                      {carried.cursor}手目まで再現
                    </button>
                  {/if}
                  <button disabled={busy} on:click={() => compareRecord(0)}>
                    配札直後から試す
                  </button>
                </div>
                <small>この画面を離れると本譜は消えます。元の記録や対局成績は変わりません。</small>
              </section>
            {/if}
            <BotSeries
              settings={config}
              {name}
              seats={deal.seats}
              bind:history={series}
              replay={openBots}
            />
            <Rules
              bind:config
              editingPreset
              {customize}
              {editModule}
              {editable}
              {takeStored}
              importSources={(add) => (sources = { ...sources, ...add })}
            />
            {#if config.modules.length}
              <div class="row">
                {#if toStore.length}
                  <button on:click={() => saveRules(toStore, false)}>
                    未保存のルール{toStore.length}件を手元に保存
                  </button>
                  <small>
                    個別に使えるようにします。設定の変更値はプリセットの下書きに残せます。
                  </small>
                {:else}<small>追加・差し替えたルールはすべて手元に保存済みです。</small>{/if}
              </div>
            {/if}
          {:else}
            {#if section === 'builder' || designer}
              <div class="spread">
                <strong>{designer ? '設定' : '条件'}からAssemblyScriptを生成</strong>
                <button
                  disabled={busy || (section === 'builder' && !!generated.error)}
                  on:click={() => (designer ? (rawPolicy = true) : convertToCode())}
                >
                  コードを直接編集
                </button>
              </div>
            {/if}
            {#if section === 'builder'}
              <label class="field">
                条件のひな形
                <select
                  value={visualExample}
                  on:change={(e) => usePattern(Number(e.currentTarget.value))}
                >
                  {#if visualExample === -1}<option value={-1}>編集中の条件</option>{/if}
                  {#each patterns as item, i}<option value={i}>{item.name}</option>{/each}
                </select>
              </label>
              <Builder bind:program />
              {#if generated.error}<p class="error" role="alert">{generated.error}</p>{/if}
            {:else if designer && replaces}
              <PolicyDesign
                part={designer}
                id={replaces}
                bind:params
                {busy}
                select={createPolicy}
              />
            {:else}
              <label class="field">
                ひな形
                <select
                  value={selected}
                  on:change={(e) => applyExample(Number(e.currentTarget.value))}
                >
                  {#if selected === -1}<option value={-1}>編集中のルール</option>{/if}
                  {#each examples as item, i}<option value={i}>{item.name}</option>{/each}
                </select>
              </label>
              <label class="field">
                適用する場所
                <select bind:value={replaces}>
                  <option value={undefined}>基本ルールの判定後に追加</option>
                  {#each ids as id}<option value={id}>
                      {systemRules[id].name}を差し替え
                    </option>{/each}
                </select>
              </label>
              {#if replacement}
                <div class="stack panel">
                  <strong>{systemRules[replacement].name}の差し替え</strong>
                  <p>{systemRules[replacement].description}</p>
                  <div>
                    <button type="button" class="link" on:click={() => customize(replacement!)}>
                      公式のコードを読み直す
                    </button>
                  </div>
                </div>
              {/if}
              <label class="field">
                AssemblyScript
                <textarea bind:value={source} rows="9" spellcheck="false" autocapitalize="off"
                ></textarea>
              </label>
              <Parameters bind:params />
            {/if}
            <h2>手元で試す</h2>
            <div class="form-grid">
              <label class="field">
                出す札<input bind:value={sample} maxlength="128" placeholder="KJQJ" />
              </label>
              <label class="field">
                場の札<input bind:value={field} maxlength="128" placeholder="空の場" />
              </label>
            </div>
            <small class="muted">
              式は <code>6=2*3</code>、Xは <code>X7|X=5</code>、スートは <code>7h</code> のように指定します。省略時はスペードです。
            </small>
            <div class="row">
              <label class="check">
                <input type="checkbox" bind:checked={context.all} />全出し
              </label>
              <label class="check">
                <input type="checkbox" bind:checked={context.revolution} />革命中
              </label>
              <label class="check">
                <input type="checkbox" bind:checked={context.drew} />ドロー済み
              </label>
            </div>
            <details>
              <summary>
                人数・手札・山札　<span class="muted num">{context.players}人</span>
              </summary>
              <div class="form-grid">
                <label class="field">
                  対局人数
                  <select bind:value={context.players}>
                    {#each Array(15) as _, i}<option value={i + 2}>{i + 2}人</option>{/each}
                  </select>
                </label>
                <label class="field">
                  手札の枚数<input
                    type="number"
                    min="1"
                    max="128"
                    bind:value={context.hand}
                    disabled={context.all}
                    placeholder="自動"
                  />
                </label>
                <label class="field">
                  山札の枚数<input
                    type="number"
                    min="0"
                    max="1024"
                    bind:value={context.remaining}
                  />
                </label>
              </div>
              <Actor bind:row={context} players={context.players} {field} />
              <small class="muted">
                この1手は公式の構成にこのルールだけを適用し、既定値で判定します。配札と先手は試し対局で確認できます。
              </small>
            </details>
            <PastPlays players={context.players} bind:history={context.history} />
            {#if original}
              <small class="muted">編集中の「{original.name}」をこのルールに更新します。</small>
            {:else if currentPreset}
              <label class="check">
                <input
                  type="checkbox"
                  bind:checked={inPreset}
                />局面比較と試し対局で「{currentPreset.name || '編集中のプリセット'}」に組み込む
              </label>
            {/if}
            <div>
              <button
                class="primary"
                on:click={test}
                disabled={busy || (section === 'builder' && !!generated.error)}
              >
                {busy && !valid
                  ? 'ビルド中…'
                  : section === 'builder'
                    ? '条件を試す'
                    : designer
                      ? '設定を試す'
                      : 'ビルドして判定'}
              </button>
            </div>
            {#if result && valid}
              <div class="panel stack" role="status">
                {#if !designer || result.policy == null}
                  <div class="row"><span>公式</span><strong>{describe(result.prior)}</strong></div>
                  <div class="row">
                    <span>{replacement ? '差し替え後' : '追加後'}</span><strong class="accent">
                      {describe(result.flags)}
                    </strong>
                  </div>
                {/if}
                {#if replacement && result.policy != null}
                  <div class="row">
                    <span>進行の例</span><strong class="accent">
                      {replacement === 'draw' &&
                      (result.forbidden & 1 || context.drew || !context.remaining)
                        ? 'この局面では引けない'
                        : policyText(replacement, result.policy)}
                    </strong>
                  </div>
                {/if}
                {#if result.drawTo != null}<strong>{extraDrawLabel(result)}</strong>{/if}
                {#if result.setup}
                  <div class="row">
                    <span>開始時</span><strong>{describeSetup(result.setup)}</strong>
                  </div>
                {/if}
                {#if result.forbidden}
                  <div class="row">
                    <span>手番</span><strong>{describeRestriction(result.forbidden)}</strong>
                  </div>
                {/if}
                {#if result.conceal}
                  <div class="row">
                    <span>対局者</span><strong>{describeConceal(result.conceal)}</strong>
                  </div>
                {/if}
                {#if result.spectator}
                  <div class="row">
                    <span>観戦者</span><strong>{describeConceal(result.spectator)}</strong>
                  </div>
                {/if}
                {#if result.trace && compiledModule}
                  <Trace steps={result.trace} modules={[compiledModule]} />
                {/if}
                {#each result.hookReads || [] as record}
                  <Reads {record} part={compiledModule} hook={record.hook} />
                {/each}
                <small class="muted number">SHA-256　{result.hash}</small>
                <div>
                  <button
                    disabled={busy}
                    on:click={() =>
                      tryPosition(declaration, result!.setup & 4 ? 4 : context.players)}
                  >
                    この局面で試し対局
                  </button>
                </div>
              </div>
            {/if}
          {/if}
          {#if testing}
            {#if isClassic(testing)}
              <Comparison
                bind:this={comparison}
                settings={testing}
                editRule={creating ? undefined : editRule}
                editable={(step) =>
                  step.module != null
                    ? editable.has(moduleKey(config.modules[step.module]))
                    : !!step.id}
                bind:suite={classicSuite}
                current={creating ? declaration : undefined}
                {tryPosition}
              />
            {:else}
              <Comparison
                bind:this={comparison}
                {tryPosition}
                settings={testing}
                editRule={creating ? undefined : editRule}
                editable={(step) =>
                  step.module != null
                    ? editable.has(moduleKey(config.modules[step.module]))
                    : !!step.id}
                bind:suite={primeSuite}
                current={creating ? declaration : undefined}
              />
            {/if}
          {:else}
            <p class="muted">
              判定後にスート、合成数の式、革命中など複数の局面をまとめて試せます。
            </p>
            <hr />
          {/if}
          <h2 bind:this={saveHeading}>保存と公開</h2>
          <label class="field">
            説明・変更点（公開時のみ、任意）
            <input
              maxlength="160"
              bind:value={releaseNote}
              placeholder="例　初めての人向けに誤宣言の上限を2枚にしました"
            />
          </label>
          {#if existing}
            <small class="muted">
              同じ名前の作品を更新します。以前の版も含めて新しい10版が公開されます。
              {#if existing.versions >= 10}更新すると最も古い版は公開されなくなります。{/if}
            </small>
            {#if beforePublish}
              <details bind:open={diffOpen}>
                <summary>公開中の{revisionTitle}と比較</summary>
                {#if diffOpen}
                  <RuleDiff
                    before={existing.settings}
                    after={beforePublish}
                    oldLabel={revisionTitle}
                    newLabel="編集中"
                    suite={isClassic(beforePublish) ? classicSuite : primeSuite}
                  />
                {/if}
              </details>
            {/if}
          {/if}
          <small class="muted">
            公開すると作者名、説明と設定{creating
              ? '・ソースコード'
              : ''}が全員に表示されます。個人情報や秘密の情報は含めないでください。
          </small>
          {#if creating && valid}
            <div class="row">
              {#if toStore.length}
                <button disabled={busy || !name.trim()} on:click={() => saveRules(toStore, true)}>
                  手元に保存
                </button>
                <small>公開せず、この端末のプリセット作成と待合室で使えます。</small>
              {:else}<small>同じ処理と初期値のルールが手元にあります。</small>{/if}
            </div>
          {/if}
          {#if failure}<pre class="error" role="alert">{failure}</pre>{/if}
          <div class="row">
            <button disabled={busy || !name.trim()} on:click={keep}>
              {updating ? '同名の下書きを更新' : '下書き保存'}
            </button>
            <button
              class="primary"
              disabled={busy || !name.trim() || (creating && !valid)}
              on:click={save}
            >
              {existing ? '同名の作品を更新' : '公開する'}
            </button>
            <button disabled={busy || (creating && !valid)} on:click={() => preview()}>
              試し対局
            </button>
            {#if creating && valid && result}
              <button
                disabled={busy || !name.trim()}
                on:click={() => combine(moduleOf(name.trim(), activeParams, result!))}
              >
                {original
                  ? 'プリセットに変更を反映'
                  : replacement
                    ? 'プリセットで差し替え'
                    : 'プリセットに追加'}
              </button>
            {/if}
            <button disabled={busy} on:click={() => browse(named ? 'named' : 'list')}>
              一覧へ戻る
            </button>
          </div>
        </div>
        <aside class="panel stack">
          {#if section === 'builder'}
            <h2>判定の順序</h2>
            {#if program.onlyTable}
              <p>出し札の判定は引き継ぎます。</p>
            {:else}
              {#each program.branches as block, i}
                <div>
                  <strong>
                    {i + 1}　{block.terms.map(describeTerm).join(block.any ? ' または ' : ' かつ ')}
                  </strong>
                  <p>{describeDecision(block.then)}</p>
                </div>
              {/each}
              <div>
                <strong>それ以外</strong>
                <p>{describeDecision(program.otherwise)}</p>
              </div>
            {/if}
            {#if program.extra}
              <div>
                <strong>追加ドロー</strong>
                {#if program.extra.terms.length}<p>
                    {program.extra.terms
                      .map(describeTerm)
                      .join(program.extra.any ? ' または ' : ' かつ ')}
                  </p>{/if}
                <p>{recipientText(program.extra)}</p>
              </div>
            {/if}
            {#if program.setup}
              <strong>対局開始時</strong>
              <p>
                {startOptions
                  .filter(([bit]) => bit & program.setup)
                  .map(([, name]) => name)
                  .join('・')}
              </p>
            {/if}
            {#if program.penalty >= 0}<p>誤宣言で引く枚数　{program.penalty}枚</p>{/if}
            {#if program.opening}<p>{openingText(program.opening)}</p>{/if}
            {#if program.lead}<p>次の場　{leadText(program.lead)}</p>{/if}
            {#each program.limits || [] as r}<p>{limitText(r)}</p>{/each}
            {#if program.mask}<p>{maskText(program.mask)}</p>{/if}
            {#if program.suggestions}<p>候補　{candidates(program.suggestions).join('・')}</p>{/if}
            <hr />
            <p>「条件を試す」で判定後に、公開せずにプリセットへ追加できます。</p>
            <p class="muted">
              対局中の判定には、ここで選んだ条件から生成するAssemblyScriptを使います。
            </p>
            {#if !generated.error}
              <details>
                <summary>生成したコード</summary>
                <pre>{generated.text}</pre>
              </details>
            {/if}
          {:else if designer}
            <h2>配札・進行・組を変える</h2>
            <ol>
              <li>変更したい内容をひな形から選び、初期値を設定します。</li>
              <li>「設定を試す」で実際の判定結果を確認します。</li>
              <li>「プリセットで差し替え」で今の構成に組み込みます。</li>
            </ol>
            <p>
              配札や交換は「試し対局」で確認できます。前局の順位で札を交換するには、1局終えて次の対局を始めてください。
            </p>
            <p>
              同じ共有キーの設定値があるときは、すでにプリセットで指定している値を引き継ぎます。
            </p>
          {:else if section === 'code'}
            <h2>ルールの書き方</h2>
            {#if replacement && policies[replacement] && !['classicGroups', 'stairs'].includes(replacement)}
              <p>
                この差し替えでは <code>policy()</code>
                が配札や進行を決めます。コード先頭に入力と返り値の範囲を記載しています。<code>
                  rule()
                </code> も残してください。
              </p>
            {:else}
              <p>札を出すたびに <code>rule()</code> を実行します。すべての入出力は整数です。</p>
            {/if}
            <details>
              <summary>最初のルールを試す</summary>
              <ol>
                <li>ひな形「出す枚数の上限」を選びます。</li>
                <li>「ビルドして判定」を押します。4枚のKJQJは上限3枚を超えるので拒否されます。</li>
                <li>既定値を4に変えてもう一度試します。今度は受理されます。</li>
                <li>「試し対局」を開き、実際に手札から出したり、botに指させたりします。</li>
                <li>名前を付けて公開し、待合室の共有プリセットから選びます。</li>
              </ol>
            </details>
            <h3>値を読む</h3>
            <p>
              <code>get(0, 0)</code> で出す枚数、<code>get(1, i)</code> で左から i 番目の札を読みます。位置は0から数えます。
            </p>
            <details>
              <summary>読み取れる値</summary>
              <table>
                <tbody>
                  {#each slots as label, i}
                    <tr><td>{i}</td><td>{label}</td></tr>
                  {/each}
                </tbody>
              </table>
            </details>
            <p>
              <code>prime(n)</code> は素数なら1、それ以外は0を返します。1回の判定で64回までです。
            </p>
            <p>
              <code>primeOffset(2)</code> は出す数に2を足して素数か調べます。128ビットを超えると-1です。1回の判定で2回まで使えます。
            </p>
            <p>
              <code>param(i)</code> は待合室の設定を読みます。同じ共有キーは値を共有します。複数選択は先頭から順に1、2、4…を足した値です。
            </p>
            <p>
              札のリストは <code>param(i)</code> が枚数、<code>card(i, j)</code> がリスト中の j 番目の札です。「指定した並びで場流し」のひな形で試せます。
            </p>
            <details>
              <summary>直近の出し札を読む</summary>
              <p>
                受理された出し札を新しい順に8手まで使えます。パスや誤宣言は飛ばします。履歴の位置は直近の手が0、1手前が1です。履歴がなければ0を返します。
              </p>
              <p>
                <code>get(48,k)</code> で枚数、<code>get(49,k)</code>
                で出した席番号に1を足した値、<code>get(50,k)</code> でその後の場流しの回数、<code>
                  get(53,k)
                </code> で直後が革命中なら1を返します。
              </p>
              <p>
                数字は <code>get(51,(k &lt;&lt; 16) | i)</code>、スートは
                <code>get(52,(k &lt;&lt; 16) | i)</code>
                で左から i 番目を読みます。<code>get(52,0)</code> なら直近の手の先頭のスートです。
              </p>
            </details>
            <h3>返り値</h3>
            <p>判定は0で変更なし、1で受理、2で誤宣言、128で拒否します。</p>
            <p>
              場流し256、革命512、逆回り1024、1人飛ばす2048、連続手番4096、終局8192を足せます。16384で、それまでの効果を除きます。
            </p>
            <details>
              <summary>配札とチーム戦</summary>
              <p>
                <code>setup()</code> でドローなし1、逆回り2、2対2のチーム戦4、ジョーカーを配らない8、先手16、1枚渡す32、1枚捨てる64を組み合わせます。指定する席は0から数えます。「ハンデ戦」のひな形で試せます。
              </p>
              <p>
                チーム戦は4人で席1・3と席2・4に分かれます。どちらかが上がったら勝ち、1人でも退出したら負けです。
              </p>
            </details>
            <details>
              <summary>操作と手札の公開を制限する</summary>
              <p>
                <code>forbid()</code> はドロー1、渡す32、捨てる64を禁止します。この中の
                <code>get(0, 0)</code> は手番の人の手札枚数です。
              </p>
              <p>
                <code>conceal()</code>
                でオープン戦の手札公開を制限できます。1は全員、2は味方以外、4は手番の人の札を伏せます。自分の手札は常に見えます。<code>
                  get(31, 0)
                </code> は閲覧者の席番号で、観戦者なら-1です。
              </p>
            </details>
            <details>
              <summary>場の札と因数式</summary>
              <p>
                素数大富豪の公式設定では、Xの1枚出しで直ちに場が流れます。連続回数は次にX以外を出すまで続きます。
              </p>
              <p>
                <code>get(32, i)</code> は場の i 番目の札、<code>get(33, i)</code> はそのスートです。「同じ数字かスートで返す」のひな形で試せます。
              </p>
              <p>
                因数と指数の札は、因数の番号を16ビット左にずらして札の位置を足します。例えば <code>
                  get(43, 1 &lt;&lt; 16)
                </code> は2つ目の因数の先頭札です。
              </p>
            </details>
            <details>
              <summary>追加ドロー</summary>
              <p>
                追加のルールは受理後に <code>drawFor()</code>
                でほかの参加者1人に札を引かせられます。<code>get(25, 0)</code> は最終判定です。
              </p>
              <p>
                返り値は <code>
                  ((seat+1) &lt;&lt; 8) | count
                </code>。席は0始まり、枚数は1〜4です。0なら前の指定を維持し、-1なら取り消します。自分や存在しない席は指定できません。
              </p>
            </details>
            <details>
              <summary>次の場を始める人</summary>
              <p>
                場を片付ける直前に追加のルールの <code>lead()</code> が返す値で、次に出す人を変えられます。席番号に1を足して返します。0は変更なし、-1は通常の先手に戻します。
              </p>
              <p>
                <code>get(28,0)</code> は通常の先手、<code>get(28,1)</code>
                は最後に出した人の次の人です。どちらも席番号に1を足した値です。<code>
                  get(28,2)
                </code> は出した瞬間の場流しなら1です。
              </p>
              <p>
                例として <code>return get(28,1)</code> と書くと最後に出した人の次の人から始まります。試し対局で実際に場を流すと確認できます。
              </p>
            </details>
            <details>
              <summary>ペナルティの調整</summary>
              <p>
                誤宣言が確定すると <code>penalty()</code> が実行されます。現在の枚数は
                <code>get(47, 0)</code> です。0〜54を返して変更するか、-1でそのままにします。
              </p>
            </details>
            <details>
              <summary>前局の順位</summary>
              <p>
                連戦では <code>get(29, 0)</code> が前局1位の席番号、<code>get(30, i)</code> が席 i の前局順位です。返る値は1から始まり、前局がなければ0です。
              </p>
            </details>
            <details>
              <summary>botへの候補手</summary>
              <p>
                <code>suggest()</code> で最大8通りの札を提案できます。<code>get(27, 0)</code>
                に0から順に候補の番号が入ります。例えば <code>0x131</code> はA、3、Aです。0で終了します。
              </p>
              <p>
                スートを選びたいときは <code>suggestIndices()</code>
                で手札の位置に1を足した番号を指定します。例えば <code>0x0103</code> は1枚目と3枚目です。
              </p>
            </details>
          {:else}
            <h2>配札を確認</h2>
            <label class="field">
              試し対局の人数
              <select
                disabled={deal.team}
                value={deal.seats}
                on:change={(e) => (seatCount = Number(e.currentTarget.value))}
              >
                {#each Array(15) as _, i}<option value={i + 2}>{i + 2}人</option>{/each}
              </select>
            </label>
            {#if validateDraft(config)}
              <p>設定の入力を確認してください。</p>
            {:else if deal.uncertain}
              <p>自作ルールが配札を変更する場合があります。試し対局で確認してください。</p>
            {:else if deal.warning && (!deal.team || seatCount === 4)}
              <p class="error">{deal.warning}</p>
            {:else}
              <p>
                {deal.copies}組で合計{deal.total}枚。{hasRule(config, 'dealAll')
                  ? '全札を配ります。'
                  : '山札は' + deal.remaining + '枚残ります。'}
              </p>
            {/if}
            {#if config.openHands}<p>{openHandsNotice(config)}</p>{/if}
            <RuleSheet settings={config} />
            <RecipeLink settings={config} seats={deal.seats} />
            {#if changes.length}
              <h3>基本設定の変更点</h3>
              {#each changes as line}<p>{line}</p>{/each}
            {/if}
            <hr />
            <h2>判定の違いを調べる</h2>
            <p>出す札や場を指定すると、公式との差や個々のルールがどう働くかを確認できます。</p>
            <hr />
            <h2>対局で使うには</h2>
            <p>
              「プレイで使う」から公開せずに部屋を作ったり、botと実戦で遊べます。別のタブでも編集を続けるときは移動前に下書きを保存してください。
            </p>
            <p>公開すると、部屋の設定にある「共有プリセット」から選べます。</p>
            <p>設定を変えた対局はレートに反映されません。</p>
            <p>自作ルールは{maxModules}件までです。同じ共有キーの設定は一緒に変わります。</p>
          {/if}
        </aside>
      </div>
    {/if}
  </div>
{/if}

<style>
  .origin {
    gap: 8px;
    padding: 16px;
  }
  .actions {
    padding: 8px 0;
    background: var(--bg);
    position: sticky;
    top: 0;
    z-index: 3;
    border-bottom: 2px solid var(--line);
  }
  .actions .link {
    padding-inline: 4px;
    font-size: var(--sm);
  }
  .actions .short {
    display: none;
  }
  .actions ~ :global(*),
  .actions ~ :global(* details),
  .actions ~ :global(* input),
  .actions ~ :global(* button),
  .actions ~ :global(* .stack) {
    scroll-margin-top: 72px;
  }
  article summary {
    font-size: var(--sm);
    color: var(--muted);
  }
  .official-code,
  .search {
    max-width: 420px;
  }
  .layout {
    display: grid;
    grid-template-columns: minmax(0, 2fr) minmax(0, 1fr);
    align-items: start;
    gap: 32px;
  }
  .layout > * {
    min-width: 0;
  }
  aside {
    font-size: var(--sm);
  }
  article {
    display: grid;
    gap: 8px;
    padding: 16px 0;
    border-bottom: 2px solid var(--line);
  }
  article:first-child {
    border-top: 2px solid var(--line);
  }
  article.recent {
    border-top-color: var(--accent);
  }
  pre {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  code,
  textarea {
    font-family: monospace;
    letter-spacing: 0;
    font-weight: 400;
  }
  textarea {
    resize: vertical;
    line-height: 1.7;
  }
  @media (max-width: 767px) {
    .actions .short {
      display: inline;
    }
    .actions .full {
      display: none;
    }
    .files,
    .actions button {
      font-size: var(--sm);
    }
    .actions button {
      padding-inline: 8px;
    }
    .actions button.link {
      padding-inline: 4px;
    }
    .layout {
      grid-template-columns: 1fr;
      gap: 24px;
    }
  }
</style>
