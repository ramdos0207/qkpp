<script lang="ts">
  import LiveSetup from './LiveSetup.svelte'
  import { TrialSession } from '../rules/trial-session'
  import { audiences, analyze, publicMoves, readingFor, type LiveOptions } from './live-screen'
  import LiveClock from './LiveClock.svelte'
  import { vibrate } from '../play/alerts'
  import LiveRanks from './LiveRanks.svelte'
  import { comparison, redraft, recoverDeal, scoreText, track, type Entry } from './live-trick'
  import SheetReview from './SheetReview.svelte'
  import OfflineReady from '../OfflineReady.svelte'
  import { onMount } from 'svelte'
  import { Maximize, Minimize } from 'lucide-svelte'
  import {
    cached,
    remember,
    online,
    prefs,
    me,
    call,
    route,
    go,
    toast,
    sound,
    type Identity,
  } from '../app'
  import { keepCopy, replaceable } from './sheet-shelf'
  import { leaveTable } from './sheet-navigation'
  import { compute, type Verification } from './compute'
  import { normalize, verdict, factors } from './notation'
  import {
    type Setup,
    type Frame,
    type Analysis,
    type Reading,
    times,
    clock,
    declared,
    scoreInput,
    scorePreview,
    blank,
    initials,
    download,
    draft,
    saveDraft,
  } from './board'
  import { mark } from './api'
  import Keypad from './Keypad.svelte'
  import ReadingBox from './Reading.svelte'

  type ClockState = Pick<Frame, 'seat' | 'values'>
  type Pending = {
    before?: ClockState
    record: string
    source: string
    values: number[]
    mistake: boolean
    award: boolean
    draw: string
    penalties: string
  }
  type Table = {
    name: string
    table: number
    players: Identity[]
    host: boolean
    role: string
    round: number
    winner: string
  }
  const [, , eventId, tableId] = $route
  const path =
    '/math/live' +
    (eventId && tableId
      ? '/' + encodeURIComponent(eventId) + '/' + encodeURIComponent(tableId)
      : '')
  const localKey = 'live.' + (eventId || '') + '.' + (tableId || '')
  const saved = cached<{
    setup: Setup
    frame: Frame
    log: Entry[]
    title: string
    recording: boolean
    configuring?: boolean
    options?: LiveOptions
    remaining?: string
    edit?: Pending
  } | null>(localKey, null)
  let setup: Setup = saved?.setup ?? {
    players: structuredClone(initials),
    minutes: 1,
    increment: 0,
    mode: 'turn',
  }
  let frame: Frame = saved?.frame ?? {
    values: setup.players.map(() => setup.minutes * 60000),
    seat: 0,
    running: false,
    reading: blank,
  }
  let log: Entry[] = saved?.log ?? []
  let recording = saved?.recording ?? false
  let configuring =
    saved?.configuring ?? !(log.length || saved?.edit?.record || frame.reading.number)
  let remaining = saved?.remaining ?? ''
  let options: LiveOptions = saved?.options ?? {
    detail: true,
    auto: !saved?.recording,
    full: !!saved?.recording,
    later: !!saved?.recording,
    audience: 'players',
  }
  let before = saved?.edit?.before
  let analysis: Analysis | undefined
  let status = ''
  let trial: TrialSession | undefined
  let title = saved?.title ?? ''
  let table: Table | undefined
  let loadingTable = false
  let submitting = false
  let attached = true
  let winner = ''
  let copyFailed = false
  let clockSettings: HTMLDetailsElement
  let screen: HTMLElement
  let fullscreen = false
  let busy = false
  let error = ''
  let input = ''
  let jokerValues: number[] = []
  let record = saved?.edit?.record ?? ''
  let source = saved?.edit?.source ?? ''
  let values = saved?.edit?.values ?? []
  let resumeOnRecord = false
  let mistake = saved?.edit?.mistake ?? false
  let award = saved?.edit?.award ?? false
  let draw = saved?.edit?.draw ?? ''
  let penalties = saved?.edit?.penalties ?? ''
  let resetConfirm = false
  let elapsed = 0
  let started = performance.now()
  let channel: BroadcastChannel | undefined
  let key = ''
  let sharing = false
  let shareUrl = ''
  let nowBusy = false
  let pending = false
  let savedOk = true
  $: places = log.filter((entry) => entry.line.endsWith('#')).map((entry) => entry.seat)
  $: complete = places.length >= setup.players.length - 1
  $: firstHandle = setup.players[places[0]]?.handle.trim().replace(/^@+/, '').toLowerCase()
  $: first = firstHandle
    ? table?.players.find((p) => p.handle.toLowerCase() === firstHandle)
    : undefined
  $: confirmed = table?.players.find((p) => p.id === table?.winner)
  $: if (eventId && tableId && $online) void loadTable()
  $: warningMs = (setup.signal ?? $prefs.countdown) * 1000
  $: low = frame.running && warningMs > 0 && frame.values[frame.seat] - elapsed <= warningMs
  frame.running = false
  $: raw = recording ? scoreInput(input) : normalize(input)
  $: preview = recording && scorePreview(raw)
  $: jokerCount = raw === 'X' ? 0 : raw.split('X').length - 1
  $: if (jokerValues.length !== jokerCount)
    jokerValues = Array.from({ length: jokerCount }, (_, i) => jokerValues[i] ?? 1)
  $: editing = recording && !!record
  $: actor = before?.seat ?? frame.seat
  $: edit = recording
    ? { before, record, source, values, mistake, award, draw, penalties }
    : undefined
  $: snapshot = { setup, frame, log, title, recording, edit, options, configuring, remaining }
  $: savedOk = remember(localKey, snapshot)
  $: fullScore = recording && options.full
  $: recovered =
    fullScore && options.later && complete
      ? recoverDeal(
          log,
          setup.players.map((p) => p.name.trim()),
          remaining,
        )
      : undefined
  $: hands =
    fullScore && !options.later
      ? setup.players.map((p) => normalize(p.hand ?? '').replaceAll('1', 'A'))
      : recovered?.hands
  $: text = scoreText(log, setup.players, complete, hands)
  $: trick = track(log, setup.players.length)
  $: caution = comparison(trick, record, frame.reading.number)
  $: used = record.split('|')[0].replace(/[=*^]/g, '').length
  $: score =
    recording && trick
      ? {
          count: trick.field?.count ?? 0,
          value: trick.field?.value ?? '',
          revolution: trick.revolution,
          places,
        }
      : undefined
  $: seat = frame.seat
  $: shouldAnalyze =
    !!key && options.audience === 'analysis' && !complete && !editing && fullScore && !options.later
  $: void updateAnalysis(shouldAnalyze, $online, hands, log, seat)
  $: if (key) void send(snapshotForCast(frame, score, log, analysis, status))

  onMount(() => {
    function update() {
      fullscreen = !!document.fullscreenElement
    }
    // Save the time actually left, rather than the start-of-turn clock.
    // Backgrounding the tab does not pause a game that is still in progress.
    function checkpoint() {
      if (frame.running)
        remember(localKey, {
          ...snapshot,
          frame: { ...frame, values: times(frame, performance.now() - started), running: false },
        })
    }
    function suspend() {
      checkpoint()
      freeze()
    }
    window.addEventListener('pagehide', suspend)
    document.addEventListener('visibilitychange', checkpoint)
    document.addEventListener('fullscreenchange', update)
    const clockTask = window.setInterval(() => {
      if (!frame.running) return
      const previous = frame.values[frame.seat] - elapsed
      elapsed = performance.now() - started
      const remaining = frame.values[frame.seat] - elapsed
      if (remaining <= 0) {
        freeze()
        sound('error')
        toast(setup.players[frame.seat].name + ' の時間切れです。')
      } else if (previous > warningMs && remaining <= warningMs) {
        sound('clock')
        vibrate($prefs)
      }
    }, 100)
    const ping = window.setInterval(() => {
      if (key) void send()
    }, 20000)
    return () => {
      attached = false
      trial?.close()
      checkpoint()
      window.removeEventListener('pagehide', suspend)
      document.removeEventListener('visibilitychange', checkpoint)
      clearInterval(clockTask)
      clearInterval(ping)
      document.removeEventListener('fullscreenchange', update)
      channel?.close()
    }
  })
  async function loadTable() {
    if (loadingTable) return
    loadingTable = true
    try {
      const current = await call<Table>('events.table', { eventId, tableId })
      if (!attached) return
      table = current
      if (table.winner || !table.players.some((p) => p.id === winner)) winner = ''
      // A first offline visit may already have saved the placeholder
      // seats. Populate them on reconnect, but never reassign a live score.
      if (
        !title &&
        !log.length &&
        !input &&
        !draw &&
        !record &&
        !frame.running &&
        setup.players.length === initials.length &&
        setup.players.every((p, i) => p.name === initials[i].name && !p.handle && !p.hand) &&
        table.players.length >= 2
      ) {
        const labels = table.players.map((p) => p.name.replaceAll('：', '・').trim())
        const distinguish = new Set(labels).size !== labels.length
        setup.players = table.players.map((p, i) => ({
          name: distinguish
            ? i + 1 + '席 ' + Array.from(labels[i]).slice(0, 18).join('')
            : labels[i],
          handle: p.handle,
        }))
        title = (table.name + ' 第' + table.round + '回戦 第' + table.table + '卓 ' + table.role)
          .trim()
          .slice(0, 60)
        recording = true
        resetClock()
      }
    } catch (e) {
      toast((e as Error).message, true)
    } finally {
      loadingTable = false
    }
  }
  async function submitWinner() {
    const player = table?.players.find((p) => p.id === winner)
    if (
      !table?.host ||
      table.winner ||
      busy ||
      $me.guest ||
      submitting ||
      !player ||
      !confirm(
        (first && first.id !== winner ? '数譜の1位と異なります。\n' : '') +
          '第' +
          table.table +
          '卓を' +
          player.name +
          'さん（@' +
          player.handle +
          '）の勝利で確定しますか？' +
          (log.length
            ? '\n数譜はこの端末に控えを残します。参加者への承認依頼は別の操作です。'
            : ''),
      )
    )
      return
    submitting = true
    freeze()
    const copy = log.length ? sheet : undefined
    try {
      await call('events.result', { eventId, tableId, winner: player.id })
      if (!attached) return
      table.winner = player.id
      // Completed tables have no scorekeeper link in the tournament list.
      // Leave a local route back to the sheet and never send it implicitly.
      if (copy) copyFailed = !keepCopy(copy)
      else go('/events/' + eventId)
    } catch (e) {
      if (!attached) return
      toast((e as Error).message, true)
      if ($online) void loadTable()
    } finally {
      submitting = false
    }
  }
  async function full() {
    try {
      if (document.fullscreenElement) await document.exitFullscreen()
      else await screen.requestFullscreen()
    } catch {
      toast('全画面にできません。ブラウザの設定をご確認ください。', true)
    }
  }
  function freeze() {
    if (!frame.running) return
    const spent = performance.now() - started
    frame = { ...frame, values: times(frame, spent), running: false }
    elapsed = 0
  }
  function start() {
    resumeOnRecord = false
    if (frame.running || complete) return
    if (frame.values[frame.seat] <= 0) {
      error = '持ち時間が残っていません。手番を進めるか時計をリセットしてください。'
      return
    }
    elapsed = 0
    started = performance.now()
    frame.running = true
  }
  function begin() {
    error = ''
    if (fullScore && !options.later && hands) {
      const invalid = hands.findIndex((h) => !/^[A2-9TJQKX]{1,128}$/.test(h))
      if (invalid >= 0) {
        error = '第' + (invalid + 1) + '席の初期手札をA〜K・Xで1〜128枚入力してください。'
        return
      }
    }
    if (
      !Number.isFinite(setup.minutes) ||
      setup.minutes < 0.1 ||
      (setup.mode === 'total' && (!Number.isFinite(setup.increment) || setup.increment < 0))
    ) {
      error = '時計の設定を確認してください。持ち時間は0.1分以上、加算は0秒以上にしてください。'
      return
    }
    clockSettings.open = false
    if (!fullScore || options.later) forgetHands()
    configuring = false
    screen.scrollIntoView({ block: 'start' })
  }
  function configure() {
    freeze()
    resumeOnRecord = false
    error = ''
    configuring = true
    screen.scrollIntoView({ block: 'start' })
  }
  function resetClock() {
    resumeOnRecord = false
    error = ''
    if (!Number.isSafeInteger(Math.ceil(setup.minutes * 60000)) || setup.minutes <= 0)
      setup.minutes = 1
    if (!Number.isSafeInteger(Math.ceil(setup.increment * 1000)) || setup.increment < 0)
      setup.increment = 0
    elapsed = 0
    frame = {
      ...frame,
      values: setup.players.map(() => setup.minutes * 60000),
      seat: frame.seat < setup.players.length ? frame.seat : 0,
      running: false,
    }
  }
  function choose(seat: number) {
    if (frame.running || busy || editing || complete || places.includes(seat)) return
    error = ''
    frame.seat = seat
    toast(setup.players[seat].name + ' が先手です。')
  }
  function adjust(seat: number, ms: number) {
    if (
      frame.running ||
      busy ||
      editing ||
      complete ||
      places.includes(seat) ||
      !Number.isFinite(ms) ||
      ms < 0
    )
      return
    frame.values[seat] = ms
    error = ''
  }
  function switchSeat(i: number) {
    if (frame.seat === i) return
    if (frame.running) next(i)
    else {
      // Selecting the starting seat or fixing the clock while paused is not a completed turn.
      frame.seat = i
      error = ''
    }
  }
  function next(seat?: number, finished = places) {
    if (finished.length >= setup.players.length - 1) {
      resumeOnRecord = false
      freeze()
      return
    }
    if (seat === undefined) {
      seat = (frame.seat + 1) % setup.players.length
      while (finished.includes(seat)) seat = (seat + 1) % setup.players.length
    }
    const active = frame.running || resumeOnRecord
    resumeOnRecord = false
    freeze()
    const index = frame.seat
    if (setup.mode === 'turn') frame.values[index] = Math.max(0.1, setup.minutes || 1) * 60000
    else frame.values[index] += Math.max(0, setup.increment || 0) * 1000
    frame.seat = seat
    if (active) start()
  }
  function addSeat() {
    setup.players = [
      ...setup.players,
      { name: '第' + (setup.players.length + 1) + '席', handle: '' },
    ]
    resetClock()
  }
  function rename(i: number, field: HTMLInputElement) {
    const name = field.value.trim()
    if (
      !name ||
      /[:：\n]/.test(name) ||
      setup.players.some((p, j) => i !== j && p.name.trim() === name)
    ) {
      field.value = setup.players[i].name
      toast('名前を変更できません。空欄、重複、コロンを避けてください。', true)
      return
    }
    setup.players[i].name = name
    log = log.map((entry) =>
      entry.seat === i
        ? { ...entry, line: name + entry.line.slice(entry.line.indexOf(':')) }
        : entry,
    )
  }
  function removeSeat(i: number) {
    setup.players = setup.players.filter((_, idx) => idx !== i)
    resetClock()
  }
  function setReading(value: Reading, body: string, isMistake: boolean) {
    frame.reading = value
    record = recording ? body : ''
    source = input
    values = [...jokerValues]
    mistake = isMistake
    sound(isMistake ? 'error' : 'tap')
  }
  function rewindSwitch() {
    if (!before) return
    resumeOnRecord = frame.running
    freeze()
    frame = { ...frame, ...before }
    before = undefined
  }
  function correct() {
    rewindSwitch()
    input = source
    jokerValues = [...values]
    record = ''
    frame.reading = blank
    error = ''
  }
  function clearTurn() {
    before = undefined
    input = record = source = draw = penalties = error = ''
    values = []
    mistake = award = false
  }
  function cancelTurn() {
    rewindSwitch()
    clearTurn()
    frame.reading = blank
    if (resumeOnRecord) start()
  }
  async function judge() {
    if (busy || complete || editing) return
    busy = true
    error = ''
    record = ''
    const wasRunning = frame.running || resumeOnRecord
    resumeOnRecord = false
    freeze()
    try {
      const { expression, record: line } = declared(raw, jokerValues)
      if (!raw) throw new Error('数が空です。数字または札を入力してください。')
      if (raw === 'X') {
        setReading(
          {
            number: 'X',
            verdict: 'ジョーカー',
            detail: '1枚出しで場流し',
            prime: false,
            mistake: false,
          },
          line,
          false,
        )
      } else if (expression.includes('=')) {
        const data = await compute<Verification>({ input: expression, op: 'check' })
        const detail = data.invalid.length
          ? '素数でない因数　' + data.invalid.join('、')
          : '右辺の積　' + data.product
        setReading(
          {
            number: data.number,
            prime: false,
            mistake: !data.valid,
            verdict: data.valid ? '正しい合成数出し' : '誤った式',
            detail,
          },
          line,
          !data.valid,
        )
        mark(data.number)
      } else {
        const data = await compute({ input: expression, op: 'number' })
        const special = data.number === '57' || data.number === '1729'
        const invalid = !data.prime && !special
        let detail =
          data.number === '57'
            ? 'グロタンディーク素数切り'
            : data.number === '1729'
              ? 'ラマヌジャン革命'
              : ''
        if (data.factors?.length && !data.prime)
          detail += (detail ? '　' : '') + factors(data.factors)
        setReading(
          {
            number: data.number,
            verdict: verdict(data.number, data.prime) + (data.probable ? '（確率的判定）' : ''),
            detail,
            prime: data.prime,
            mistake: false,
          },
          line,
          invalid,
        )
        mark(data.number, 'lookup', data.prime ? [] : (data.factors ?? []))
      }
      input = ''
      resumeOnRecord = recording && wasRunning
      if (options.auto) {
        // Keep the declarer's seat and time for confirmation, undo and reload.
        if (recording) before = { seat: frame.seat, values: [...frame.values] }
        next(
          ['57', 'X'].includes(frame.reading.number) && !expression.includes('=') && !mistake
            ? frame.seat
            : undefined,
        )
      }
    } catch (e) {
      error = (e as Error).message
    } finally {
      busy = false
      if (wasRunning && !resumeOnRecord) start()
    }
  }
  function append(pass = false) {
    error = ''
    const player = setup.players[actor]
    if (
      setup.players.some((p) => !p.name.trim() || /[:：\n]/.test(p.name)) ||
      new Set(setup.players.map((p) => p.name.trim())).size !== setup.players.length
    ) {
      error = '名前が未入力、不正または重複しています。卓の設定で確認してください。'
      return
    }
    const picked = fullScore ? normalize(draw).replaceAll('1', 'A') : ''
    const penalty = fullScore ? normalize(penalties).replaceAll('1', 'A') : ''
    const valid = /^[A2-9TJQKX]*$/
    if (
      !valid.test(picked) ||
      picked.length > 1 ||
      (!pass && mistake && (!valid.test(penalty) || penalty.length > 128))
    ) {
      error = '札を読めません。ドローは1枚まで、A〜K・X で入力してください。'
      return
    }
    const [body, ...tail] = record.split('|')
    if (!pass && body.includes('0')) {
      error = '0の札はありません。T または X の宣言で入力してください。'
      return
    }
    if (!before && frame.running) {
      resumeOnRecord = true
      freeze()
    }
    let line = player.name.trim() + ':' + (picked ? 'D(' + picked + ')' : '')
    if (pass) line += frame.values[frame.seat] <= 0 ? '% timeout' : '%'
    else
      line +=
        body +
        (mistake ? ',P(' + penalty + ')' : '') +
        tail.map((x) => '|' + x).join('') +
        (award && !mistake ? '#' : '')
    log = [
      ...log,
      {
        line,
        seat: actor,
        values: before?.values ?? [...frame.values],
        reading: pass ? undefined : frame.reading,
      },
    ]
    const cut =
      !pass &&
      !body.includes('=') &&
      ['57', 'X'].includes(frame.reading.number) &&
      !mistake &&
      !award
    const finished = line.endsWith('#') ? [...places, actor] : places
    const switched = !!before
    clearTurn()
    if (!switched) next(cut ? actor : undefined, finished)
    else if (finished.length >= setup.players.length - 1) freeze()
    else if (finished.includes(frame.seat)) {
      // A cut turned out to be a finish. Do not award another increment.
      const running = frame.running
      freeze()
      do frame.seat = (frame.seat + 1) % setup.players.length
      while (finished.includes(frame.seat))
      if (running) start()
    }
  }
  function undo() {
    remaining = ''
    resumeOnRecord = false
    const entry = log.at(-1)
    if (!entry) return
    if (entry.line.endsWith('#') && places[0] === entry.seat) winner = ''
    freeze()
    frame.seat = entry.seat
    frame.values = [...entry.values]
    log = log.slice(0, -1)
    clearTurn()
    frame.reading = entry.reading ?? blank
    try {
      const value = redraft(entry)
      draw = value.draw
      penalties = value.penalties
      award = value.award
      mistake = value.mistake
      if (value.input && entry.reading) {
        source = value.input
        values = value.jokerValues
        record = declared(source, values).record
      } else {
        input = value.input
        jokerValues = value.jokerValues
      }
    } catch {
      toast('戻した手の入力を復元できません。札を入力し直してください。', true)
    }
  }
  function forgetHands() {
    setup.players = setup.players.map(({ name, handle }) => ({ name, handle }))
  }
  function clearLog() {
    if (key) void share()
    options.audience = 'players'
    configure()
    remaining = ''
    forgetHands()
    copyFailed = false
    winner = ''
    log = []
    award = mistake = false
    frame.reading = blank
    frame.seat = 0
    resetClock()
    resetConfirm = false
    clearTurn()
  }
  $: sheet = {
    title,
    text,
    offline: true,
    members: Object.fromEntries(setup.players.map((p) => [p.name.trim(), p.handle.trim()])),
  }
  function review() {
    freeze()
    if (!replaceable(draft(), sheet)) return
    leaveTable(path, text)
    saveDraft(sheet)
    go('/math/import')
  }
  async function updateAnalysis(
    enabled: boolean,
    online: boolean,
    deal: string[] | undefined,
    entries: Entry[],
    turn: number,
  ) {
    trial?.close()
    trial = undefined
    analysis = undefined
    status = ''
    if (!enabled || !deal) return
    if (!online) {
      status = '分析には通信が必要です。'
      return
    }
    const session = new TrialSession()
    trial = session
    status = '分析中…'
    try {
      const result = await analyze(session, deal, entries, turn)
      if (trial !== session || !attached) return
      analysis = result
      status = ''
    } catch {
      if (trial === session && attached)
        status = '分析できません。卓で配札・手順と通信を確認してください。'
    } finally {
      session.close()
      if (trial === session) trial = undefined
    }
  }
  function snapshotForCast(
    current = frame,
    field = score,
    entries = log,
    estimate = analysis,
    message = status,
  ): Frame {
    const audience = options.audience
    return {
      audience,
      seat: current.seat,
      reading: readingFor(current.reading, audience !== 'players'),
      running: current.running,
      values: times(current, current.running ? performance.now() - started : 0).map(Math.ceil),
      score: field,
      ...(audience !== 'players' && recording && { recent: publicMoves(entries) }),
      ...(audience === 'analysis' && { analysis: estimate, status: message }),
    }
  }
  async function share() {
    sharing = true
    try {
      if (key) {
        const previous = key
        key = shareUrl = ''
        channel?.postMessage('closed')
        channel?.close()
        if (!previous.startsWith('local-')) await call('math.cast', { key: previous, close: true })
      } else {
        key = $online
          ? (await call('math.cast', { frame: snapshotForCast() })).key
          : 'local-' + crypto.randomUUID()
        channel = new BroadcastChannel('qk-screen-' + key)
        channel.onmessage = (e) => {
          if (e.data === 'request') channel?.postMessage(snapshotForCast())
        }
        shareUrl = location.origin + location.pathname + '#/math/mirror/' + key
      }
    } catch (e) {
      toast((e as Error).message, true)
    } finally {
      sharing = false
    }
  }
  async function send(projected = snapshotForCast()) {
    channel?.postMessage(projected)
    if (!key || key.startsWith('local-') || !$online) return
    if (nowBusy) {
      pending = true
      return
    }
    nowBusy = true
    try {
      await call('math.cast', { key, frame: projected })
    } catch (e) {
      toast((e as Error).message, true)
    } finally {
      nowBusy = false
      if (pending) {
        pending = false
        if (key) void send()
      }
    }
  }
</script>

<section class="stack live" bind:this={screen}>
  {#if !savedOk}<p role="alert" class="error">
      端末に記録を保存できません。画面を離れる前に数譜をファイルに保存してください。
    </p>{/if}
  {#if configuring}
    <LiveSetup bind:setup bind:options bind:recording locked={!!log.length} />
  {:else}
    <div class="clock stack">
      <div class="row">
        {#each times(frame, elapsed) as remaining, i}
          <button
            class="seat"
            class:active={!complete && i === frame.seat}
            disabled={busy || complete || editing || places.includes(i)}
            class:expired={remaining <= 0}
            on:click={() => switchSeat(i)}
          >
            <span>{setup.players[i].name}</span><strong class="num">
              {places.includes(i)
                ? places.indexOf(i) + 1 + '位'
                : complete
                  ? setup.players.length + '位'
                  : clock(remaining)}
            </strong>
          </button>
        {/each}
      </div>
      {#if low}
        <small role="status" class="warning">残り{warningMs / 1000}秒以内です。</small>
      {/if}
      <div class="spread">
        <div class="row">
          <!-- Undo restores a declaration for correction. Keep its seat fixed,
             but let the scorekeeper resume or pause that player's clock. -->
          <button disabled={complete || busy} on:click={() => (frame.running ? freeze() : start())}>
            {frame.running ? '一時停止' : '時計を開始'}
          </button>
          <button disabled={complete || busy || editing} on:click={() => next()}>次の手番</button>
        </div>
        {#if document.fullscreenEnabled}
          <button class="icon" on:click={full} aria-label={fullscreen ? '全画面を終了' : '全画面'}>
            {#if fullscreen}<Minimize size={20} />{:else}<Maximize size={20} />{/if}
          </button>
        {/if}
      </div>
    </div>
    <div class="spread">
      <strong>{recording ? (fullScore ? '記録係・フル数譜' : '記録係') : '審判'}</strong>
      <button class="link" disabled={busy || editing || !!key || sharing} on:click={configure}>
        設定に戻る
      </button>
    </div>
    <div class="board">
      <div class="stack results">
        <ReadingBox value={readingFor(frame.reading, options.detail)} />
        {#if !record && !input && source && !complete}
          <div>
            <button class="link" disabled={busy} on:click={correct}>判定した数を入力欄へ</button>
          </div>
        {/if}
        {#if complete}
          <h3>終局</h3>
          <div class="row"><button disabled={busy} on:click={undo}>1手戻す</button></div>
        {:else if recording}
          <div class="spread">
            <h3>{setup.players[actor].name}{before ? ' の記録' : ' の手番'}</h3>
            {#if options.detail && trick?.revolution}<strong class="accent">革命中</strong>{/if}
          </div>
          {#if options.detail && trick && log.length}
            <div class="row" aria-label="標準ルールでの場">
              {#if trick.field}
                <strong class="number">場　{trick.field.value}（{trick.field.count}枚）</strong>
                <small>
                  {setup.players[trick.field.seat]?.name}　{trick.revolution
                    ? '小さい'
                    : '大きい'}数で返す
                  {trick.passed ? '　パス' + trick.passed + '人' : ''}
                </small>
              {:else}
                <strong>場は空です。</strong>
                {#if trick.cleared}<small>{trick.cleared}で場流し</small>{/if}
              {/if}
            </div>
          {/if}
          {#if record}
            <div class="row">
              <strong class="number">{record}</strong>
              <button class="link" disabled={busy} on:click={correct}>宣言を直す</button>
              <button class="link" disabled={busy} on:click={cancelTurn}>判定を取り消す</button>
            </div>
            {#if options.detail && caution}<p class="warning" role="status">
                {caution}　記録を続ける場合は卓のルールを確認してください。
              </p>{/if}
          {/if}
          {#if fullScore || (record && !mistake)}
            <div class="row">
              {#if fullScore}
                <label class="field">
                  ドロー（任意）<input
                    bind:value={draw}
                    disabled={busy}
                    maxlength="1"
                    aria-label="引いた札"
                  />
                </label>
                {#if record && mistake}
                  <label class="field">
                    ペナルティの札<input bind:value={penalties} maxlength="128" disabled={busy} />
                  </label>
                {/if}
              {/if}
              {#if record && !mistake}<label class="check">
                  <input type="checkbox" bind:checked={award} />上がり
                </label>{/if}
            </div>
          {/if}
          {#if fullScore}
            {#if record && mistake}
              <small class:warning={normalize(penalties).length !== used}>
                ペナルティ {normalize(penalties)
                  .length}枚　標準は{used}枚です。山札が足りなければ実際に引いた札だけを記録します。
              </small>
            {/if}
            {#key log.length}
              <LiveRanks bind:draw bind:penalties disabled={busy} many={!!record && mistake} />
            {/key}
          {/if}
          <div class="row">
            <button class="primary" disabled={!record || busy} on:click={() => append()}>
              記録する
            </button>
            <button disabled={busy || editing} on:click={() => append(true)}>パスを記録</button>
            {#if log.length}<button disabled={busy} on:click={undo}>1手戻す</button>{/if}
          </div>
        {/if}
      </div>
      <form class="stack panel" on:submit|preventDefault={judge}>
        <Keypad
          bind:value={input}
          title="宣言された数または式"
          mode="live"
          placeholder={recording ? 'QK または 12 13' : ''}
          disabled={busy || complete || editing}
        />
        {#if preview && options.detail}
          <small class="number">記録する札　{preview}</small>
        {/if}
        {#if jokerCount}
          <div class="row">
            {#each jokerValues as _, i}
              <label class="field">
                X{i + 1}
                <select bind:value={jokerValues[i]}>
                  {#each Array(14) as _, j}<option value={j}>{j}</option>{/each}
                </select>
              </label>
            {/each}
          </div>
        {/if}
        <button class="primary" disabled={busy || complete || editing}>
          {busy ? '判定中…' : '判定する'}
        </button>
      </form>
    </div>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
  {/if}
  {#if table}
    <section class="stack">
      <h2>{table.name}　第{table.round}回戦 第{table.table}卓 {table.role}</h2>
      {#if table.winner}
        <p role="status">
          大会結果は登録済みです。{confirmed
            ? '勝者　' + confirmed.name + '（@' + confirmed.handle + '）'
            : ''}
        </p>
        {#if first && table.winner !== first.id}
          <small class="warning">大会結果と数譜の1位が異なります。</small>
        {/if}
      {:else if table.host}
        <label class="field">
          勝者<select bind:value={winner} disabled={submitting}>
            <option value="">勝者を選択</option>
            {#each table.players as p}<option value={p.id}>{p.name} (@{p.handle})</option>{/each}
          </select>
        </label>
        {#if first}
          <div class="row">
            <span>数譜の1位　{first.name}（@{first.handle}）</span>
            <button
              class="link"
              disabled={submitting || winner === first.id}
              on:click={() => (winner = first?.id || '')}
            >
              1位を選ぶ
            </button>
          </div>
          {#if winner && winner !== first.id}<small class="warning" role="status">
              選択した勝者と数譜の1位が異なります。結果を確認してください。
            </small>{/if}
        {/if}
      {:else}<small class="muted">結果は大会の主催者が登録します。</small>{/if}
      {#if log.length}
        <small>
          大会結果の登録と数譜の承認は別々です。図鑑に反映するには参加者本人の承認が必要です。
        </small>
        {#if copyFailed}
          <p class="warning" role="alert">
            数譜の控えを残せませんでした。大会に戻る前にファイルに保存してください。
          </p>
          <div><button on:click={() => download(text, title)}>数譜をファイルに保存</button></div>
        {/if}
      {/if}
      <div class="row">
        {#if table.host && !table.winner}<button
            disabled={!winner || busy || submitting || loadingTable || !$online || $me.guest}
            on:click={submitWinner}
          >
            大会に結果を登録
          </button>{/if}
        {#if log.length}
          <button disabled={busy || submitting} on:click={review}>承認依頼の準備</button>
        {/if}
        {#if submitting}
          <small role="status">結果を登録しています…</small>
        {:else}
          <a href={'#/events/' + eventId}>大会に戻る</a>
          {#if !table.host && !table.winner && $online}
            <button class="link" disabled={loadingTable} on:click={loadTable}>
              大会結果を確認
            </button>
          {/if}
        {/if}
      </div>
    </section>
  {:else if eventId && tableId}
    <div class="row">
      {#if !$online}<small>通信が戻ると大会の情報を取得します。</small>
      {:else if loadingTable}<small>大会の卓を確認しています。</small>
      {:else}<button on:click={loadTable}>大会の卓を再読み込み</button>{/if}
      <a href={'#/events/' + eventId}>大会に戻る</a>
    </div>
  {/if}
  <details bind:this={clockSettings}>
    <summary>卓と時計の設定</summary>
    <div class="panel stack">
      <label class="field">対局名<input bind:value={title} maxlength="60" /></label>
      {#each setup.players as _, i}
        <div class="row player">
          <label class="field">
            第{i + 1}席の名前<input
              maxlength="24"
              value={setup.players[i].name}
              disabled={busy}
              on:change={(e) => rename(i, e.currentTarget)}
            />
          </label>
          <label class="field">ID（任意）<input bind:value={setup.players[i].handle} /></label>
          <button
            disabled={busy ||
              editing ||
              frame.running ||
              !configuring ||
              log.length > 0 ||
              setup.players.length <= 2}
            on:click={() => removeSeat(i)}
          >
            外す
          </button>
        </div>
      {/each}
      <div class="row">
        <button
          disabled={busy ||
            editing ||
            frame.running ||
            !configuring ||
            log.length > 0 ||
            setup.players.length >= 128}
          on:click={addSeat}
        >
          席を追加
        </button>
      </div>
      {#if log.length}<small>席の名前を変更すると、この卓の数譜にも反映されます。</small>{/if}
      <LiveClock
        bind:setup
        {frame}
        {places}
        disabled={busy || complete || editing}
        initial={!log.length}
        reset={resetClock}
        {choose}
        {adjust}
      />
    </div>
  </details>
  {#if configuring}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <button class="primary" on:click={begin}>{log.length ? '対局に戻る' : '対局を始める'}</button>
  {:else}
    <details>
      <summary>画面をミラーリング</summary>
      <div class="stack panel">
        <p>
          <strong>{audiences[options.audience]}</strong>　リンクを知っている人に共有します。{$online
            ? '別端末でも開けます。'
            : '通信がない間はこの端末の別タブで開けます。'}
        </p>
        <div>
          {#if options.audience === 'analysis'}
            <p class="warning">
              配札と手順をサーバーで分析し、推定勝率と候補手を共有します。競技者には見せないでください。
            </p>
          {/if}
          {#if key}<small>共有範囲を変えるには共有を停止して設定に戻ってください。</small>{/if}
          <button on:click={share} disabled={sharing}>{key ? '共有を停止' : 'リンクを作る'}</button>
        </div>
        {#if shareUrl}
          <a href={shareUrl} target="_blank" rel="noreferrer">{shareUrl}</a>
          <div>
            <button
              on:click={() =>
                navigator.clipboard
                  .writeText(shareUrl)
                  .then(() => toast('リンクをコピーしました。'))
                  .catch(() => toast('リンクを選択してコピーしてください。', true))}
            >
              リンクをコピー
            </button>
          </div>
        {/if}
      </div>
    </details>
  {/if}
  <OfflineReady />
  {#if log.length && !configuring}
    <h2>数譜　{log.length}手</h2>
    {#if recovered}
      {@const last = setup.players.findIndex((_, i) => !places.includes(i))}
      <div class="stack panel">
        <h3>数譜から初期手札を補完</h3>
        <label class="field">
          {setup.players[last].name}の残った札
          <input class="number" bind:value={remaining} placeholder="例　35X" maxlength="256" />
        </label>
        {#if recovered.error}
          <p class="error" role="alert">{recovered.error}</p>
        {:else if !remaining}
          <small>
            上がった席の初期手札を補いました。最後の席は残った札を入力すると数譜に反映されます。
          </small>
        {:else}
          <p role="status">全席の初期手札を数譜に反映しました。</p>
        {/if}
      </div>
    {:else if complete && text.includes(':()')}
      <small>手番がなかった人も含め、先頭に全員の席を「名前:()」の形で記録しました。</small>
    {/if}
    {#if complete || options.detail}
      <pre class="panel number">{text}</pre>
    {/if}
    {#if complete}
      <SheetReview {text} {title} names={setup.players.map((p) => p.name)} source={sheet} {path} />
    {/if}
    <div class="row">
      <button disabled={busy} on:click={review}>記録を確認</button>
      <button on:click={() => download(text, title)}>数譜を保存</button>
      <button disabled={busy} on:click={() => keepCopy(sheet)}>控えを保存</button>
      {#if resetConfirm}
        <button
          class="primary"
          disabled={busy}
          on:click={() => {
            if (keepCopy(sheet)) clearLog()
          }}
        >
          控えを残して次へ
        </button>
        <button class="danger" disabled={busy} on:click={clearLog}>数譜を消して次の対局へ</button>
        <button on:click={() => (resetConfirm = false)}>戻る</button>
      {:else}<button disabled={busy} on:click={() => (resetConfirm = true)}>次の対局</button>{/if}
    </div>
    <small>
      控えは「取り込む」から開けます。{$me.guest
        ? 'ゲストの控えはこのブラウザを使う人も開けます。'
        : '控えはこのブラウザでアカウントごとに保存します。'}
    </small>
  {/if}
</section>

<style>
  .live:fullscreen {
    background: var(--bg);
    padding: 16px;
    overflow: auto;
  }
  .clock {
    position: sticky;
    top: 0;
    z-index: 2;
    background: var(--bg);
    padding: 8px 0;
    gap: 8px;
  }
  .seat {
    font-size: var(--sm);
    flex: 1 1 120px;
    background: var(--surface);
    min-width: 0;
    flex-wrap: wrap;
  }
  .seat:disabled {
    opacity: 1;
    color: var(--muted);
  }
  .seat strong {
    font-size: var(--xl);
  }
  .seat.active {
    background: var(--accent-fill);
    color: var(--on-accent);
    border-color: var(--accent-fill);
  }
  .expired {
    background: var(--surface);
    color: var(--error);
    border-color: var(--error);
  }
  .board {
    display: grid;
    gap: 24px;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    align-items: start;
  }
  .results {
    grid-column: 2;
    grid-row: 1;
  }
  .player label {
    flex: 1;
  }
  .player {
    align-items: end;
  }
  .row label.field {
    max-width: 144px;
  }
  .player label.field {
    max-width: none;
  }
  details .panel {
    margin-top: 8px;
  }
  pre {
    white-space: pre-wrap;
    max-height: 300px;
    overflow: auto;
    font-family: inherit;
  }
  @media (max-width: 767px) {
    .board {
      display: flex;
      flex-direction: column;
      gap: 16px;
      align-items: stretch;
    }
    .live :global(.reading) {
      min-height: 100px;
    }
    .seat {
      padding: 4px;
      gap: 4px;
    }
  }
</style>
