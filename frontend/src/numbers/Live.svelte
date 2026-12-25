<script lang="ts">
  import { onMount, untrack } from 'svelte'
  import { featureDescriptions } from '../rules/types'
  import LiveSetup from './LiveSetup.svelte'
  import { TrialSession } from '../rules/trial-session'
  import { analyze, publicMoves, readingFor, type LiveOptions } from './live-screen'
  import LiveClock from './LiveClock.svelte'
  import LiveClockBar from './LiveClockBar.svelte'
  import LiveTableEvent, { type EventTable } from './LiveTableEvent.svelte'
  import LiveMirrorPanel from './LiveMirrorPanel.svelte'
  import LiveScorePanel from './LiveScorePanel.svelte'
  import { vibrate } from '../play/alerts'
  import LiveRanks from './LiveRanks.svelte'
  import { comparison, redraft, recoverDeal, liveSheet, track, type Entry } from './live-trick'
  import OfflineReady from '../OfflineReady.svelte'
  import { cached, remember, online, prefs, me, call, route, go, toast, sound } from '../app'
  import { compute, type Verification } from './compute'
  import { normalize, verdict, factors } from './notation'
  import {
    type Setup,
    type Frame,
    type Analysis,
    type Reading,
    times,
    declared,
    scoreInput,
    scorePreview,
    blank,
    initials,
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
  const [, , eventId, tableId, gameIndex] = $route
  const game = Number(gameIndex || 0)
  const path =
    '/math/live' +
    (eventId && tableId
      ? '/' +
        encodeURIComponent(eventId) +
        '/' +
        encodeURIComponent(tableId) +
        (game ? '/' + game : '')
      : '')
  const localKey = 'live.' + (eventId || '') + '.' + (tableId || '') + (game ? '.' + game : '')
  const saved = cached<{
    setup: Setup
    frame: Frame
    log: Entry[]
    title: string
    recording: boolean
    configuring: boolean
    options: LiveOptions
    remaining: string
    edit?: Pending
  } | null>(localKey, null)
  let setup: Setup = $state(
    saved?.setup ?? {
      players: $state.snapshot(initials),
      minutes: 1,
      increment: 0,
      mode: 'turn',
    },
  )
  let frame: Frame = $state(
    untrack(() =>
      saved?.frame
        ? { ...saved.frame, running: false }
        : {
            values: setup.players.map(() => setup.minutes * 60000),
            seat: 0,
            running: false,
            reading: blank,
          },
    ),
  )
  let log: Entry[] = $state(saved?.log ?? [])
  let recording = $state(saved?.recording ?? false)
  let configuring = $state(saved?.configuring ?? true)
  let remaining = $state(saved?.remaining ?? '')
  let options: LiveOptions = $state(
    saved?.options ?? {
      detail: true,
      auto: true,
      full: false,
      later: false,
      audience: 'players',
    },
  )
  let before = $state(saved?.edit?.before)
  let analysis = $state<Analysis>()
  let status = $state('')
  let trial: TrialSession | undefined
  let title = $state(saved?.title ?? '')
  let table = $state<EventTable>()
  let loadingTable = $state(false)
  let submitting = $state(false)
  let attached = true
  let winner = $state('')
  let screen = $state<HTMLElement>()!
  let fullscreen = $state(false)
  let busy = $state(false)
  let error = $state('')
  let input = $state('')
  let jokerValues: number[] = $state([])
  let record = $state(saved?.edit?.record ?? '')
  let source = $state(saved?.edit?.source ?? '')
  let values = $state(saved?.edit?.values ?? [])
  let resumeOnRecord = false
  let mistake = $state(saved?.edit?.mistake ?? false)
  let award = $state(saved?.edit?.award ?? false)
  let draw = $state(saved?.edit?.draw ?? '')
  let penalties = $state(saved?.edit?.penalties ?? '')
  let resetConfirm = $state(false)
  let elapsed = $state(0)
  let started = performance.now()
  let channel: BroadcastChannel | undefined
  let key = $state('')
  let sharing = $state(false)
  let shareUrl = $state('')
  let nowBusy = false
  let pending = false
  let savedOk = $state(true)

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
      const current = await call<EventTable>('events.table', { eventId, tableId })
      if (!attached) return
      table = { ...current, host: current.host && current.games.length === game }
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
        setup.players.every((p, i) => p.name === initials[i].name && !p.uid && !p.hand) &&
        table.players.length >= 2
      ) {
        const labels = table.players.map((p) => p.name.replaceAll('：', '・').trim())
        const distinguish = new Set(labels).size !== labels.length
        setup.players = table.players.map((p, i) => ({
          name: distinguish
            ? i + 1 + '席 ' + Array.from(labels[i]).slice(0, 18).join('')
            : labels[i],
          uid: p.id,
        }))
        title = (
          table.name +
          ' 第' +
          table.round +
          '回戦 第' +
          table.table +
          '卓 ' +
          table.role +
          (table.target > 1 ? ' 第' + (game + 1) + '局' : '')
        )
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
          '）の勝利で確定しますか？',
      )
    )
      return
    submitting = true
    freeze()
    try {
      await call('events.result', { eventId, tableId, game, winner: player.id })
      if (!attached) return
      if (table.target > 1) await loadTable()
      else table.winner = player.id
      if (!log.length) go('/events/' + eventId)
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
    setup.players = [...setup.players, { name: '第' + (setup.players.length + 1) + '席' }]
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
            detail: 'Xの1枚出しで場を流します。',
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
            ? featureDescriptions.cut57.name
            : data.number === '1729'
              ? featureDescriptions.revolution1729.name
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
    setup.players = setup.players.map(({ name, uid }) => ({ name, uid }))
  }
  function clearLog() {
    if (key) void share()
    options.audience = 'players'
    configure()
    remaining = ''
    forgetHands()
    winner = ''
    log = []
    award = mistake = false
    frame.reading = blank
    frame.seat = 0
    resetClock()
    resetConfirm = false
    clearTurn()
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
          if (e.data === 'request') channel?.postMessage($state.snapshot(snapshotForCast()))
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
    channel?.postMessage($state.snapshot(projected))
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
  const places = $derived(
    log.filter((entry) => entry.line.endsWith('#')).map((entry) => entry.seat),
  )
  const complete = $derived(places.length >= setup.players.length - 1)
  const first = $derived(table?.players.find((p) => p.id === setup.players[places[0]]?.uid))
  const confirmed = $derived(table?.players.find((p) => p.id === table?.winner))
  $effect(() => {
    if (eventId && tableId && $online) void untrack(loadTable)
  })
  const warningMs = $derived((setup.signal ?? $prefs.countdown) * 1000)
  const low = $derived(
    frame.running && warningMs > 0 && frame.values[frame.seat] - elapsed <= warningMs,
  )
  const raw = $derived(recording ? scoreInput(input) : normalize(input))
  const preview = $derived(recording && scorePreview(raw))
  const jokerCount = $derived(raw === 'X' ? 0 : raw.split('X').length - 1)
  $effect(() => {
    if (jokerValues.length !== jokerCount)
      jokerValues = Array.from({ length: jokerCount }, (_, i) => jokerValues[i] ?? 1)
  })
  const editing = $derived(recording && !!record)
  const actor = $derived(before?.seat ?? frame.seat)
  const edit = $derived(
    recording ? { before, record, source, values, mistake, award, draw, penalties } : undefined,
  )
  const snapshot = $derived({
    setup,
    frame,
    log,
    title,
    recording,
    edit,
    options,
    configuring,
    remaining,
  })
  $effect(() => {
    savedOk = remember(localKey, snapshot)
  })
  const fullScore = $derived(recording && options.full)
  const names = $derived(setup.players.map((p) => p.name.trim()))
  const recovered = $derived(
    fullScore && options.later && complete ? recoverDeal(log, names, remaining) : undefined,
  )
  const hands = $derived(
    fullScore && !options.later
      ? setup.players.map((p) => normalize(p.hand ?? '').replaceAll('1', 'A'))
      : recovered?.hands,
  )
  const sheet = $derived(liveSheet(log, names, complete, hands))
  const trick = $derived(track(log, setup.players.length))
  const caution = $derived(comparison(trick, record, frame.reading.number))
  const used = $derived(record.split('|')[0].replace(/[=*^]/g, '').length)
  const score = $derived(
    recording && trick
      ? {
          count: trick.field?.count ?? 0,
          value: trick.field?.value ?? '',
          revolution: trick.revolution,
          places,
        }
      : undefined,
  )
  const seat = $derived(frame.seat)
  const shouldAnalyze = $derived(
    !!key &&
      options.audience === 'analysis' &&
      !complete &&
      !editing &&
      fullScore &&
      !options.later,
  )
  $effect(() => {
    void updateAnalysis(shouldAnalyze, $online, hands, log, seat)
  })
  $effect(() => {
    if (key) void send(snapshotForCast(frame, score, log, analysis, status))
  })
</script>

<section class="stack live" bind:this={screen}>
  {#if !savedOk}<p role="alert" class="error">
      端末に記録を保存できません。画面を離れる前に数譜をファイルに保存してください。
    </p>{/if}
  {#if !configuring}
    <LiveClockBar
      {setup}
      {frame}
      {elapsed}
      {places}
      {complete}
      {busy}
      {editing}
      {low}
      {warningMs}
      {fullscreen}
      {switchSeat}
      toggleClock={() => (frame.running ? freeze() : start())}
      nextTurn={() => next()}
      toggleFull={full}
    />
    <div class="spread">
      <strong>{recording ? (fullScore ? '審判+記録・フル数譜' : '審判+記録') : '審判'}</strong>
      <button class="link" disabled={busy || editing || !!key || sharing} onclick={configure}>
        設定に戻る
      </button>
    </div>
    <div class="board">
      <div class="stack results">
        <ReadingBox value={readingFor(frame.reading, options.detail)} />
        {#if !record && !input && source && !complete}
          <div>
            <button class="link" disabled={busy} onclick={correct}>判定した数を入力欄へ</button>
          </div>
        {/if}
        {#if complete}
          <h3>終局</h3>
          <div class="row"><button disabled={busy} onclick={undo}>1手戻す</button></div>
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
                {#if trick.cleared}
                  {@const reason =
                    trick.cleared === 'X' ? featureDescriptions.jokerCut.name : trick.cleared}
                  <small>{reason}で場が流れました。</small>
                {/if}
              {/if}
            </div>
          {/if}
          {#if record}
            <div class="row">
              <strong class="number">{record}</strong>
              <button class="link" disabled={busy} onclick={correct}>宣言を直す</button>
              <button class="link" disabled={busy} onclick={cancelTurn}>判定を取り消す</button>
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
                ペナルティ {normalize(penalties).length}枚（標準{used}枚）
              </small>
            {/if}
            {#key log.length}
              <LiveRanks bind:draw bind:penalties disabled={busy} many={!!record && mistake} />
            {/key}
          {/if}
          <div class="row">
            <button class="primary" disabled={!record || busy} onclick={() => append()}>
              記録する
            </button>
            <button disabled={busy || editing} onclick={() => append(true)}>パスを記録</button>
            {#if log.length}<button disabled={busy} onclick={undo}>1手戻す</button>{/if}
          </div>
        {/if}
      </div>
      <form
        class="stack panel"
        onsubmit={(event) => {
          event.preventDefault()
          judge()
        }}
      >
        <Keypad
          bind:value={input}
          title="宣言された数または式"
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
  <LiveTableEvent
    {table}
    {eventId}
    {tableId}
    {game}
    {first}
    {confirmed}
    bind:winner
    {busy}
    {submitting}
    {loadingTable}
    {submitWinner}
    {loadTable}
  />
  {#if !configuring}
    <LiveMirrorPanel audience={options.audience} {key} {shareUrl} {sharing} {share} />
  {/if}
  {#if log.length && !configuring}
    <LiveScorePanel
      logCount={log.length}
      {setup}
      {places}
      {recovered}
      bind:remaining
      {complete}
      showDetail={options.detail}
      {sheet}
      {title}
      {path}
      {busy}
      bind:resetConfirm
      {clearLog}
    />
  {/if}
  <div class:board={configuring} class="settings">
    {#if configuring}
      <LiveSetup bind:setup bind:options bind:recording locked={!!log.length} />
    {/if}
    <section class="stack">
      <h2>卓と時計の設定</h2>
      <div class="panel stack">
        <label class="field">対局名<input bind:value={title} maxlength="60" /></label>
        <div class="form-grid" class:pair={setup.players.length === 2}>
          {#each setup.players as _, i}
            <div class="row player">
              <label class="field">
                第{i + 1}席の名前<input
                  maxlength="24"
                  value={setup.players[i].name}
                  disabled={busy}
                  onchange={(e) => rename(i, e.currentTarget)}
                />
              </label>
              {#if setup.players.length > 2}
                <button
                  disabled={busy || editing || frame.running || !configuring || log.length > 0}
                  onclick={() => removeSeat(i)}
                >
                  外す
                </button>
              {/if}
            </div>
          {/each}
        </div>
        <div class="row">
          <button
            disabled={busy ||
              editing ||
              frame.running ||
              !configuring ||
              log.length > 0 ||
              setup.players.length >= 128}
            onclick={addSeat}
          >
            席を追加
          </button>
          {#if !log.length}
            <button
              disabled={busy || complete || editing || frame.running}
              onclick={() => choose(Math.floor(Math.random() * setup.players.length))}
            >
              先手を抽選
            </button>
          {/if}
        </div>
        {#if log.length}<small>席の名前を変更すると、この卓の数譜にも反映されます。</small>{/if}
        <LiveClock
          bind:setup
          {frame}
          {places}
          disabled={busy || complete || editing}
          initial={!log.length}
          reset={resetClock}
          {configuring}
          {adjust}
        >
          {#if configuring}
            {#if error}<p class="error" role="alert">{error}</p>{/if}
            <button class="primary" onclick={begin}>
              {log.length ? '対局に戻る' : '対局を始める'}
            </button>
          {/if}
        </LiveClock>
      </div>
    </section>
  </div>
  <OfflineReady />
</section>

<style>
  .live:fullscreen {
    background: var(--bg);
    padding: 16px;
    overflow: auto;
  }
  .board {
    display: grid;
    gap: 24px;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    align-items: start;
  }
  .settings.board {
    grid-template-columns: minmax(0, 2fr) minmax(0, 3fr);
  }
  .pair {
    grid-template-columns: repeat(2, minmax(0, 1fr));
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
  }
</style>
