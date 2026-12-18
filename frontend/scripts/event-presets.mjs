// End-to-end contract for the actual compiler, Wasmi host and shipped presets.
import { readFileSync, readdirSync } from 'node:fs'
import { after, before, test } from 'node:test'
import { setTimeout as wait } from 'node:timers/promises'
import { startServer } from './test-server.mjs'
import { create } from './local-client.mjs'
import assert from 'node:assert/strict'
import { strategySource } from '../../rules/bots/source.js'
import { parse, stringify } from 'smol-toml'
import { playSeries, summarize } from '../src/rules/events/trial-bots.ts'
import { example as project, titles, versions, placedFiles } from '../src/rules/events/catalog.js'

const read = (path) => readFileSync(new URL(path, import.meta.url), 'utf8')
const dir = '../../rules/presets/'
const files = Object.fromEntries(
  readdirSync(new URL(dir, import.meta.url), { recursive: true })
    .filter((f) => /\.(ts|toml)$/.test(f))
    .map((f) => ['/' + f, read(dir + f)]),
)
let server, client
before(async () => {
  server = await startServer()
  client = await create(true, server.origin)
})
after(async () => {
  client?.disconnect()
  await server?.stop()
})

// Keep the integration run within the same per-author window as the editor.
let windowStart = 0,
  builds = 0
async function build(project) {
  if (builds === 40 && Date.now() - windowStart < 61000)
    await wait(61000 - (Date.now() - windowStart))
  if (Date.now() - windowStart >= 61000) {
    windowStart = Date.now()
    builds = 0
  }
  builds++
  return (await client.request('rules.build', { project })).buildId
}
const compileBot = (bot) => build({ bot })
const { strategies } = JSON.parse(read('../../rules/bots/catalog.json'))
const patterns = JSON.parse(read('../../rules/bots/patterns.json'))
const strategy = (id) => {
  const name = strategies[id]
  return strategySource(
    name,
    (file) => read('../../rules/bots/strategies/' + file + '.ts'),
    patterns,
  )
}
function fixture(toml, { picker, ...sources }, bot = picker) {
  return { preset: parse(toml), sources, bot }
}
async function request(op, { bundle, ...data } = {}) {
  if (bundle) {
    // Tests can edit the deck between deals. Build the edited TOML once per change.
    const toml = stringify(bundle.preset)
    if (bundle.last !== toml) {
      bundle.buildId = await build(placedFiles({ toml, sources: bundle.sources }))
      bundle.last = toml
    }
    data.buildId = bundle.buildId
    if (op === 'start' && bundle.bot)
      data.botBuildId = bundle.botBuildId ??= await compileBot(bundle.bot)
  }
  await wait(20) // Keep the socket below 60 requests per second.
  return client.request('trial.run', { slot: 1, command: { op: 'events.' + op, ...data } })
}
const act = (view, id, input = {}) =>
  request('act', { revision: view.revision, input: { id, ...input } })
function example(id) {
  const { toml, sources } = project(id === 'prime' ? 'standard' : id, files)
  return fixture(toml, sources, strategy(id === 'prime' ? 'standard' : id))
}
test('every preset version accepts a separate strategy that can play a renamed copy', async () => {
  for (const id of Object.keys(titles)) {
    for (const version of versions(id)) {
      const { toml, sources } = project(id, files, version)
      const bundle = fixture(toml, sources, strategy(id))
      assert.equal(bundle.preset.bot, undefined)
      assert.match(bundle.bot, /export function choose/)
      bundle.preset.name = 'コピー'
      const start = await request('start', { bundle, players: 2, seed: 11 })
      assert.equal(start.hasBot, true, id)
      const turn = await request('bot', { revision: start.revision })
      assert.equal(turn.revision, 1, id)
      if (id === 'minimal') assert.equal(turn.hands[0].length, 0)
      const undo = await request('undo')
      const retry = await request('bot', { revision: undo.revision })
      assert.deepEqual(retry.hands, turn.hands, id)
      assert.deepEqual(retry.field, turn.field, id)
    }
  }

  // Changing the strategy's scoring produces new bytecode. The trial
  // still needs enough fuel to match the full book against hands with X.
  const { toml, sources } = project('standard', files)
  const edited = fixture(toml, sources, strategy('standard').replace('use * 90', 'use * 95'))
  assert.notEqual(edited.bot, strategy('standard'))
  for (const seed of [1, 2, 3, 11, 57, 1729]) {
    await request('start', { bundle: edited, players: 2, seed })
    assert.equal((await request('bot', { revision: 0, seed, level: 5 })).revision, 1)
  }
})
test('trial opponents use their own view, level and seed, independent of the viewer', async () => {
  const bundle = example('minimal')
  const seed = 57
  const first = await request('start', { bundle, players: 2, seed, viewer: 1 })
  assert.ok(first.hands[0].every((c) => c.card === '?'))
  assert.ok(first.hands[1].every((c) => c.id !== null))
  const spectator = await request('view', { bots: [true, false] })
  assert.ok(spectator.hands.flat().every((c) => c.card === '?'))
  await assert.rejects(() => request('reference', { wasm: 'broken' }))
  const bot = { revision: 0, seed, reference: true, level: 5, viewer: 1 }
  await assert.rejects(() => request('bot', bot), /比較用bot/)
  const buildId = await compileBot(
    `
    import { addCandidate, cardId, localBotsOnly, value } from "./sdk"
    export function generate(level:i32, seed:i32):void {
      if (value("/hands/1/0/card") != "?" || localBotsOnly()) return
      if (seed == 57 && level == 5)
        addCandidate('{"id":"play","cards":{"cards":[' + cardId(0).toString() + ']}}')
    }
    export function choose(level:i32, seed:i32):i32 { return 0 }
  `,
  )
  await request('reference', { buildId })
  for (const level of [0, 1, 6]) await assert.rejects(() => request('bot', { ...bot, level }))
  await assert.rejects(() => request('bot', { ...bot, seed: 58 }))
  const second = await request('bot', bot)
  assert.equal(second.turn, 1)
  assert.equal(second.hands[0].length, first.hands[0].length - 1)
  await assert.rejects(() => request('bot', bot))
  assert.deepEqual((await request('undo', { viewer: 1 })).hands, first.hands)
  assert.deepEqual(await request('bot', bot), second)
  assert.deepEqual((await request('bot', { revision: 1, seed })).ranks, [2, 1])
  assert.deepEqual(await request('restart', { seed, viewer: 1 }), first)
  assert.deepEqual(await request('bot', bot), second)
  await request('start', { bundle, players: 2, seed })
  await assert.rejects(() => request('bot', bot), /比較用bot/)
})

test('bot series rotates entrants over independent deals and counts complete rotations only', async () => {
  const bundle = example('minimal')
  const buildId = await compileBot(
    `
    import { addCandidate, cardId, localBotsOnly } from "./sdk"
    export function generate(level:i32, seed:i32):void {
      if (level == 2 && localBotsOnly())
        addCandidate('{"id":"play","cards":{"cards":[' + cardId(0).toString() + ']}}')
    }
    export function choose(level:i32, seed:i32):i32 { return 0 }
  `,
  )
  const seats = [
    { kind: 'reference', level: 2 },
    { kind: 'current', level: 3 },
  ]
  const run = (op, input) => request(op.slice(7), input)
  async function play(seats, limit) {
    const plan = { seats, seed: 37, deals: 2, limit }
    const initial = await request('start', {
      bundle,
      players: seats.length,
      seed: plan.seed,
      batch: true,
    })
    assert.deepEqual(initial, { turn: 0, revision: 0, ranks: [] })
    await request('reference', { buildId })
    const games = []
    await playSeries(run, initial, plan, ({ game }) => game && games.push(game))
    return games
  }
  const games = await play(seats, 2)
  assert.deepEqual(
    games.map((g) => [g.seed, g.rotation, g.moves, ...g.ranks]),
    [
      [37, 0, 2, 2, 1],
      [37, 1, 1, 2, 1],
      [38, 0, 2, 2, 1],
      [38, 1, 1, 2, 1],
    ],
  )
  assert.deepEqual(await play(seats, 2), games)
  assert.deepEqual(summarize(games, seats).pairs, { first: 0, second: 2, tied: 0 })
  assert.deepEqual(summarize(await play([seats[1], seats[1]], 2), seats).pairs, {
    first: 0,
    second: 0,
    tied: 2,
  })
  assert.equal(summarize(games.slice(0, 3), seats).count, 2)
  const limited = summarize(await play(seats, 1), seats)
  assert.equal(limited.count, 0)
  assert.equal(limited.cutoffs, 2)
  assert.equal(limited.results[1].rate, '—')
  const three = [...seats, seats[1]]
  const results = summarize(await play(three, 3), three)
  assert.equal(results.count, 6)
  assert.deepEqual(
    results.results.map((p) => p.wins),
    [0, 4, 2],
  )
  assert.equal(results.results[0].average, '3.00')
  assert.equal(results.results[1].rate, '66.7%')
})

test('doubt hides the play, restores the exact position, rejects stale, hidden and duplicate inputs', async () => {
  const bundle = example('doubt')
  const opening = await request('start', { bundle, players: 3 })
  const [{ id, card }] = opening.hands[0]
  const input = { cards: { cards: [id] } }
  await assert.rejects(() => act(opening, 'doubt'))
  await assert.rejects(() => act(opening, 'play', { cards: { cards: [id, id] } }))
  const hidden = await act(opening, 'play', input)
  assert.equal(hidden.field[0].cards[0], '?')
  assert.equal((await request('view', { viewer: -1 })).field[0].cards[0], '?')
  assert.equal((await request('view', { viewer: 0 })).field[0].cards[0], card)
  await assert.rejects(() => act(opening, 'pass'))
  await assert.rejects(() => act(hidden, 'collect'))
  const open = await act(hidden, 'doubt')
  assert.equal(open.field[0].cards[0], card)
  assert.equal(open.turn, card[0] === 'A' ? 1 : 0)
  assert.deepEqual((await request('undo')).field, hidden.field)
  assert.deepEqual((await request('redo')).field, open.field)
  const collected = await request('timeout')
  assert.equal(collected.field.length, 0)
  assert.equal(collected.hands.flat().length, 52)
  assert.equal(collected.turn, 1 - open.turn)
  assert.equal(collected.displays.find((d) => d.id === 'nextRank').value, '2')
})
test('doubt asks only the current checker and identifies the original claim after a pass', async () => {
  const bundle = example('doubt')
  const display = (view, id) => view.displays.find((d) => d.id === id)
  const opening = await request('start', { bundle, players: 3, seed: 57 })
  const first = await request('timeout')
  assert.equal(first.turn, 1)
  assert.equal((await request('view', { viewer: 0 })).field[0].cards[0], opening.hands[0][0].card)
  const second = await act(first, 'pass')
  assert.equal(second.turn, 2)
  for (const viewer of [-1, 0, 1, 2]) {
    const view = await request('view', { viewer })
    assert.equal(display(view, 'claim').label, '席1の宣言')
    assert.equal(display(view, 'claim').value, 'A')
    assert.equal(!!display(view, 'question'), viewer === 2)
    assert.deepEqual(
      view.actions.map((a) => a.id),
      viewer === 2 ? ['doubt', 'pass'] : [],
    )
  }
  const next = await request('timeout')
  assert.equal(next.turn, 1)
  assert.equal(display(next, 'nextRank').value, '2')
  for (const honest of [true, false]) {
    const { id, card } = next.hands[1].find((c) => (c.card[0] === '2') === honest)
    const check = await act(next, 'play', { cards: { cards: [id] } })
    const open = await act(await act(check, 'pass'), 'doubt')
    const loser = honest ? 0 : 1
    assert.equal(open.turn, loser)
    assert.equal(display(open, 'result').value, honest ? 'ダウト失敗' : 'ダウト成功')
    const observer = await request('view', { viewer: -1 })
    assert.deepEqual(
      observer.field.map((row) => row.cards),
      [['?'], [card]],
    )
    assert.equal((await request('view', { viewer: 0 })).field[0].cards[0], opening.hands[0][0].card)
    assert.equal(observer.log[check.revision - 1].text, '宣言(2)')
    assert.equal(display(observer, 'claim').label, '席2の宣言')
    assert.equal(display(observer, 'collector').value, `席${loser + 1}が場札2枚を引き取ります。`)
    const collected = await act(open, 'collect')
    assert.equal(collected.turn, 1 - loser)
    assert.equal(collected.hands[loser].length, check.hands[loser].length + 2)
    assert.equal(display(collected, 'nextRank').value, '3')
    assert.deepEqual(collected.field, [])
    for (let i = collected.revision; i > next.revision; i--) await request('undo')
  }
})
test('doubt advances one rank per face-down card across collections, departures and K', async () => {
  const bundle = example('doubt')
  let view = await request('start', { bundle, players: 4 })
  for (const rank of ['A', '2', '3', '4', '5', '6', '7', '8', '9', '10', 'J', 'Q', 'K', 'A']) {
    assert.equal(view.displays.find((d) => d.id === 'nextRank').value, rank)
    const actor = view.turn
    const card = view.hands[actor].find((c) => c.card[0] !== (rank === '10' ? 'T' : rank))
    const check = await act(view, 'play', { cards: { cards: [card.id] } })
    assert.equal(check.log.at(-1).text, `宣言(${rank})`)
    const open = await act(check, 'doubt')
    assert.equal(open.log.at(-1).text, 'ダウト成功')
    assert.equal(open.turn, actor)
    view = rank === '2' ? await request('leave', { seat: actor }) : await act(open, 'collect')
    assert.equal(view.turn, check.turn)
    assert.deepEqual(view.field, [])
  }
  assert.deepEqual(view.discard, ['?'])
  assert.equal((await request('undo')).displays.find((d) => d.id === 'claim').value, 'A')
  assert.equal((await request('redo')).displays.find((d) => d.id === 'nextRank').value, '2')
})
test('the doubt bot plays an honest ace and catches a provable bluff in a three-seat game', async () => {
  const bundle = example('doubt')
  const honest = await request('start', { bundle, players: 3, seed: 0 })
  assert.ok(honest.hands[0].some((c) => c.card[0] === 'A'))
  await request('bot', { revision: honest.revision })
  assert.equal((await request('view', { viewer: 0 })).field[0].cards[0][0], 'A')

  const bluff = await request('start', { bundle, players: 3, seed: 26 })
  const check = await request('bot', { revision: bluff.revision })
  assert.equal(check.field[0].cards[0], '?')
  assert.equal(check.hands[1].filter((c) => c.card[0] === 'A').length, 4)
  const reveal = await request('bot', { revision: check.revision })
  assert.equal(reveal.log.at(-1).text, 'ダウト成功')
  const next = await request('bot', { revision: reveal.revision })
  assert.equal(next.turn, 1)
  assert.equal(next.displays.find((d) => d.id === 'nextRank').value, '2')
})
test('doubt waits for the last card to be settled and stops prompting after the game', async () => {
  const bundle = example('doubt')
  // Deal a single card to each seat to exercise all three endings.
  for (const rank of ['A', '5']) {
    bundle.preset.deck.cards = Object.fromEntries(
      Array.from('A23456789TJQK').flatMap((r) =>
        Array.from('shdc', (s) => [r + s, r === rank && s !== 'c' ? 1 : 0]),
      ),
    )
    const start = await request('start', { bundle, players: 3 })
    const check = await act(start, 'play', { cards: { cards: [start.hands[0][0].id] } })
    const last = await act(check, 'pass')
    assert.equal(last.hands[0].length, 0)
    assert.deepEqual(last.ranks, [])
    const passed = await act(last, 'pass')
    assert.deepEqual(passed.ranks, [1, 2, 2])
    assert.deepEqual(passed.displays, [])
    // The introductory bot lets the last declaration through, even for a provable bluff.
    const intro = await request('bot', { revision: (await request('undo')).revision, level: 1 })
    assert.deepEqual(intro.ranks, [1, 2, 2])
    // The standard checker challenges a play that would otherwise win.
    const open = await request('bot', { revision: (await request('undo')).revision })
    assert.ok(open.actions.some((a) => a.id === 'collect'))
    assert.deepEqual(open.ranks, [])
    const taken = await request('timeout')
    if (rank === 'A') {
      assert.deepEqual(taken.ranks, [1, 2, 2])
      assert.deepEqual(taken.displays, [])
    } else {
      assert.deepEqual(taken.ranks, [])
      assert.equal(taken.hands[0].length, 1)
      assert.equal(taken.turn, 2)
    }
  }
})
async function dealWith(bundle, wanted) {
  for (let seed = 0; seed < 500; seed++) {
    const start = await request('start', { bundle, seed })
    const hand = start.hands[0].slice(),
      ids = []
    for (const name of wanted) {
      const i = hand.findIndex((c) => (Array.isArray(wanted) ? c.card : c.card[0]) === name)
      if (i < 0) break
      ids.push(hand.splice(i, 1)[0].id)
    }
    if (ids.length === wanted.length) return { start, ids }
  }
  throw Error('no matching seed')
}
test('a copied composite strategy can shed its face cards and finish with legal equations', async () => {
  const bundle = example('composite')
  bundle.preset.name = '合成数のコピー'
  for (const seed of [11, 57, 1729]) {
    let view = await request('start', { bundle, players: 2, seed })
    while (!view.ranks.length && view.revision < 180) {
      view = await request('bot', { revision: view.revision, seed })
      assert.doesNotMatch(view.log.at(-1).text, /,P\(/)
    }
    assert.equal(view.ranks.length, 2, 'seed ' + seed)
  }
})
test('composite requires an equation except for X, 57 and 1729', async () => {
  const bundle = example('composite')
  const deal = (wanted) => dealWith(bundle, wanted)
  for (const rank of ['7', '6']) {
    const { start, ids } = await deal(rank)
    const foul = await act(start, 'play', { cards: { cards: ids } })
    assert.deepEqual(foul.field, [])
    assert.equal(foul.hands[0].length, 12)
    assert.equal(foul.log[0].text, rank + ',P(?)')
  }
  const { start, ids } = await deal('623')
  const play = await act(start, 'play', {
    cards: { cards: [ids[0]], 'factors.0.base': [ids[1]], 'factors.1.base': [ids[2]] },
    rows: { factors: 2 },
  })
  assert.equal(play.log[0].text, '6=2*3')
  assert.equal(play.field[0].cards.length, 1)
  assert.equal(play.discard.length, 2)
  for (const cards of ['X', '57', 'A729']) {
    const { start, ids } = await deal(cards)
    const result = await act(start, 'play', { cards: { cards: ids } })
    assert.equal(result.log[0].text, cards)
    assert.equal(
      result.displays.some((d) => d.id === 'revolution'),
      cards === 'A729',
    )
    assert.equal(result.field.length, cards === 'A729' ? 1 : 0)
  }
})
test('numeric faces are single cards and special numbers are preset parameters', async () => {
  const bundle = example('prime')
  bundle.preset.deck.cards = { ...deckCards({ '2s': 4 }), 593: 4, 14: 4, 0: 4 }
  bundle.preset.deck.jokers = 0
  Object.assign(bundle.preset.params, { handSize: 8, cutNumber: 5932, revolutionNumber: 14 })
  const { start, ids } = await dealWith(bundle, ['593', '2s', '14', '0'])
  const play = (...cards) => act(start, 'play', { cards: { cards } })
  await assert.rejects(() => play(ids[3]))
  const one = await play(ids[0])
  assert.equal(one.log[0].text, '593')
  assert.deepEqual(one.field[0].cards, ['593'])
  assert(one.displays.some((x) => x.id === 'number' && x.value === '593'))
  assert.equal(one.hands[0].length, 7)
  const cut = await dealWith(bundle, ['593', '2s'])
  const cleared = await act(cut.start, 'play', { cards: { cards: cut.ids } })
  assert.equal(cleared.turn, 0)
  assert.deepEqual(cleared.discard, ['593', '2s'])
  const rev = await dealWith(bundle, ['14'])
  const flipped = await act(rev.start, 'play', { cards: { cards: rev.ids } })
  assert(flipped.displays.some((x) => x.id === 'revolution'))
  assert.deepEqual(flipped.field[0].cards, ['14'])
})

test('the third solo joker eliminates its player and undo restores the warning', async () => {
  const bundle = example('prime')
  bundle.preset.params.handSize = 3
  bundle.preset.deck.jokers = 30
  const { start, ids } = await dealWith(bundle, 'XXX')
  let view = start
  for (const id of ids) {
    view = await act(view, 'play', { cards: { cards: [id] } })
  }
  assert.deepEqual(view.ranks, [2, 1])
  assert.equal(view.log.at(-1).text, 'X')
  assert(view.displays.some((d) => d.id === 'jokerOut' && d.seat === 0))
  const prior = await request('undo')
  assert(prior.players[0].active)
  assert(prior.displays.some((d) => d.id === 'jokerWarning'))
  assert.deepEqual((await request('redo')).ranks, view.ranks)
})

test('prime compares, cuts, recycles, declares X and checks repeated factors', async () => {
  const bundle = example('prime')
  const initial = await request('start', { bundle, players: 5 })
  assert.equal(initial.deck.length, 108 - 55)
  assert.equal(initial.hands[0].length, 11)
  const drawn = await act(initial, 'draw')
  assert.equal(drawn.hands[0].length, 12)
  await assert.rejects(() => act(drawn, 'draw'))
  const passed = await request('timeout')
  assert.equal(passed.log[0].text, 'D(?)')
  assert.equal(passed.log[1].text, '% timeout')
  bundle.preset.params.handSize = 27
  const deal = (wanted) => dealWith(bundle, wanted)
  const { start, ids } = await deal('5222A3')
  const form = {
    cards: {
      cards: ids.slice(0, 2),
      'factors.0.base': [ids[2]],
      'factors.0.exponent': [ids[3]],
      'factors.1.base': ids.slice(4),
    },
    rows: { factors: 2 },
  }
  const accepted = await act(start, 'play', form)
  assert.equal(accepted.log[0].text, '52=2^2*A3')
  assert.equal(accepted.field[0].cards.length, 2)
  assert.equal(accepted.discard.length, 4)
  const refilled = await act(accepted, 'draw')
  assert.deepEqual(refilled.deck, accepted.discard.slice(1))
  const card = refilled.hands[1][0]
  await assert.rejects(() => act(refilled, 'play', { cards: { cards: [card.id] } }))
  assert.equal((await request('view')).revision, 2)
  const cut = await deal('57')
  const fresh = await act(cut.start, 'play', { cards: { cards: cut.ids } })
  assert.equal(fresh.turn, 0)
  assert.equal(fresh.turnNumber, 2)
  assert.deepEqual(fresh.field, [])
  assert.equal(fresh.discard.length, 2)
  const rev = await deal('A729')
  assert(
    (await act(rev.start, 'play', { cards: { cards: rev.ids } })).displays.some(
      (x) => x.id === 'revolution',
    ),
  )
  const joker = await deal('X7')
  for (const d of [undefined, 0, 14]) {
    await assert.rejects(() =>
      act(joker.start, 'play', {
        cards: { cards: joker.ids },
        declarations: { [joker.ids[0]]: d },
      }),
    )
  }
  const good = await act(joker.start, 'play', {
    cards: { cards: joker.ids },
    declarations: { [joker.ids[0]]: 5 },
  })
  assert.equal(good.log[0].text, 'X7|X=5')
  const foul = await deal('99')
  const penalty = await act(foul.start, 'play', { cards: { cards: foul.ids } })
  assert.equal(penalty.hands[0].length, 27)
  for (const viewer of [-1, 0, 1])
    assert.equal((await request('view', { viewer })).log[0].text, '99,P()')
  assert(penalty.hands[0].every((c) => c.card === '?' && c.id == null))
  bundle.preset.params.handSize = 11
  const wrong = await deal('823')
  const wrongInput = {
    cards: { cards: [wrong.ids[0]], 'factors.0.base': wrong.ids.slice(1) },
    rows: { factors: 1 },
  }
  await act(wrong.start, 'play', wrongInput)
  for (const viewer of [1, -1]) {
    const v = await request('view', { viewer })
    assert.equal(v.log[0].text, '8=23,P(???)')
    assert(v.hands[0].every((c) => c.card === '?' && c.id == null))
    assert.equal(v.hands[0].length, 14)
  }
})
const toml = `
name="自由ルール"
[[rules]]
id="deal"
rule="deal"
version="1"
[[rules]]
id="judge"
rule="judge"
version="1"
[events]
onStart=["deal"]
onPlay=["deal","judge"]
onResolve=["judge"]
onGameEnd=["judge"]
[[actions]]
id="play"
type="button"
[[displays]]
id="state"
type="text"
position="game"
value={ state="gameState",key="result" }
`
test('a separate bot can play for its own action using only the seat view', async () => {
  const source =
    toml +
    `
[[actions]]
id="selectPrize"
type="button"
onClick="Select"
[[actions.inputs]]
name="prize"
type="integer"
min=1
max=10
`
  const rules = {
    deal: `export function onStart():void {
      deck[0].move(players[1])
      gameState["result"]="7"
    }
    export function onPlay():void { return reject() }`,
    judge: `export function Select():void {
      if (action.int("prize") != 7) return reject()
      gameState["picked"]="yes"
    }
    export function onPlay():void {}
    export function onResolve():void { if (gameState["picked"]=="yes") finish([1,2]) }
    export function onGameEnd():void {}`,
  }
  await assert.rejects(
    build({ toml: source + '\n[bot]\nsource="picker"', sources: rules }),
    /source/,
  )
  const picker = `import { hasAction, display, size, value, submit } from "./sdk"
    export function choose(level:i32, seed:i32):i32 {
      if (!hasAction("selectPrize") || size("/hands/1") != 1 ||
          value("/hands/1/0/card") != "?" || value("/hands/1/0/id") != "") return -1
      return submit('{"id":"selectPrize","values":{"prize":' + display("state") + '}}')
    }`
  const bundle = fixture(source, { ...rules, picker })
  await assert.rejects(() => request('validate', { bundle, botWasm: 'AA==' }))
  const initial = await request('start', { bundle })
  assert.equal(initial.hasBot, true)
  await assert.rejects(() => request('bot', { revision: 1 }))
  const played = await request('bot', { revision: initial.revision })
  assert.deepEqual(played.ranks, [1, 2])
  assert.deepEqual((await request('undo')).ranks, [])
  assert.deepEqual((await request('redo')).ranks, played.ranks)
})
test('a custom game can rank book matches, plan a finish and count sampled ranks', async () => {
  const bundle = fixture(toml, {
    deal: `export function onStart():void {
        for (let i = 0; i < 3; i++) deck[0].move(players[0])
        deck[0].move(players[1])
      }
      export function onPlay():void {
        if (action.cards.length != 2) return reject()
        action.cards[0].move(discard)
        action.cards[1].move(discard)
        nextTurn()
        return accept()
      }`,
    judge: `export function onPlay():void {}
      export function onResolve():void {}
      export function onGameEnd():void {}`,
    picker: `import { startBook, remember, rank, matchCardId, cardId, cover, prioritize, addBookCandidates,
        matches, matchWidth, count, plan, sampleCounts, sampledCount, sampledCanMake,
        candidateHandIndex, value, shortlist } from "./sdk"
      export function generate(level:i32, seed:i32):void {
        assert(startBook() == 3)
        const symbols = "0A23456789TJQKX"
        const pair = symbols.charAt(rank(0)) + symbols.charAt(rank(1))
        remember(pair + " " + symbols.charAt(rank(2)))
        assert(matches() == 2 && matchWidth(0) == 2 && matchCardId(0, 0) == cardId(0))
        assert(cover(-1) == 0 && cover(0) == 1 && cover(0, 0) == -1 && cover(0, 1) == 1)
        prioritize(0, level * 10)
        prioritize(1, 1)
        assert(addBookCandidates(2) == 2)
        remember(pair + symbols.charAt(rank(2)))
        assert(shortlist(1, 2) == 1 && cover(0) == 1 && cover(-1) == 1)
        assert(startBook(true) == 0 && matches() == 0)
      }
      export function choose(level:i32, seed:i32):i32 {
        assert(count() == 2 && plan(0) == level * 10 && plan(1) == 1)
        sampleCounts(0x7ffe)
        assert(sampledCount(0) == 3 && sampledCount(1) == 1)
        assert(candidateHandIndex(0, 0) == 0 && candidateHandIndex(0, 1) == 1)
        assert(candidateHandIndex(0, 2) == -1)
        const symbols = "0A23456789TJQKX"
        const pattern = symbols.charAt(rank(0)) + "=" + symbols.charAt(rank(1)) + "^" + symbols.charAt(rank(2))
        assert(sampledCanMake(0, pattern) && !sampledCanMake(1, pattern))
        assert(!sampledCanMake(0, pattern + "*2"))
        assert(value("/hands/1/0/card") == "?")
        return 0
      }`,
  })
  const initial = await request('start', { bundle })
  const played = await request('bot', { revision: initial.revision })
  assert.equal(played.turn, 1)
  assert.equal(played.hands[0].length, 1)
  assert.deepEqual(
    played.discard,
    initial.hands[0].slice(0, 2).map((card) => card.card),
  )
})
test('a bot generates arbitrary inputs and scores trials from its original seat', async () => {
  const source =
    toml +
    `
[[actions]]
id="take"
type="button"
onClick="Take"
[[actions.inputs]]
name="amount"
type="integer"
min=1
max=3
`
  const bundle = fixture(source, {
    deal: `export function onStart():void {
        deck[0].move(players[0])
        deck[0].move(players[1])
      }
      export function onPlay():void { return reject() }`,
    judge: `export function Take():void {
        const amount = action.int("amount")
        if (amount == 3) return reject()
        for (let i = 0; i < amount; i++) deck[0].move(currentPlayer)
        nextTurn()
      }
      export function onPlay():void {}
      export function onResolve():void {}
      export function onGameEnd():void {}`,
    picker: `import { addCandidate, afterSize, afterValue, count, plan, rejected, remainingMs, sampleWith, saveBest, size, value } from "./sdk"
      export function generate(level:i32, seed:i32):void {
        assert(count() == 0)
        for (let n = 1; n <= 3; n++) {
          assert(addCandidate('{"id":"take","values":{"amount":' + n.toString() + '}}', n) == n-1)
        }
      }
      function evaluate(i:i32):i32 {
        assert(value("/turn") == "0" && afterValue("/turn") == "1")
        assert(afterValue("/hands/1/0/card") == "?" && afterValue("/hands/1/0/id") == "")
        assert(afterValue("/hands/0/0/card") == value("/hands/0/0/card"))
        const gain = afterSize("/hands/0") - size("/hands/0")
        assert(gain == plan(i))
        return gain
      }
      export function choose(level:i32, seed:i32):i32 {
        assert(count() == 3 && remainingMs() == 0)
        let best = -1, high = rejected
        for (let i = 0; i < count(); i++) {
          const score = sampleWith(i, 0, evaluate)
          assert((score == rejected) == (i == 2))
          if (score > high) { high = score; best = saveBest(i) }
        }
        saveBest(0)
        return best
      }`,
  })
  const initial = await request('start', { bundle })
  const played = await request('bot', { revision: initial.revision })
  assert.equal(played.revision, initial.revision + 1)
  assert.equal(played.turn, 1)
  assert.deepEqual(
    played.hands.map((cards) => cards.length),
    [3, 1],
  )
  assert.deepEqual((await request('undo')).hands, initial.hands)
})
test('skipped handlers roll back; completed games are visible before onGameEnd; series can end', async () => {
  const bundle = fixture(toml, {
    deal: `export function onStart():void {
  deck[0].move(players[0])
  deck[0].move(players[1])
  gameState["result"]=games.length==0?"初局":games[0].gameState["result"]
  if (games.length>0) {
    const log=games[0].history
    assert(log.length==1 && log[0].action.cards[0].symbol==games[0].gameState["played"])
  }
 }
 export function onPlay():void{
  gameState["result"]="skip"
  action.cards[0].move(discard)
  nextTurn(players[0])
 }`,
    judge: `export function onPlay():void{
  if(gameState["result"]=="skip" || currentPlayer.hand.length!=1) return reject()
  gameState["result"]="勝ち"
  gameState["played"]=action.cards[0].symbol
  action.cards[0].move(field)
  return accept()
 }
 export function onResolve():void{finish([1,2])}
 export function onGameEnd():void{if(games.length==2&&games[1].players[0].place==1)finishSeries([1,2])}`,
  })
  let view = await request('start', { bundle })
  assert.equal(view.displays[0].value, '初局')
  for (let i = 0; i < 2; i++) {
    if (i) view = await request('next', { seed: 171 })
    if (i) assert.equal(view.displays[0].value, '勝ち')
    view = await act(view, 'play', { cards: { cards: [view.hands[0][0].id] } })
    assert.equal(view.discard.length, 0)
    assert.equal(view.field.length, 1)
    assert.deepEqual(view.ranks, [1, 2])
  }
  assert.deepEqual(view.seriesRanks, [1, 2])
  await assert.rejects(() => request('next'))
})

test('custom buttons enforce dynamic inputs, per-turn limits and rollback on errors', async () => {
  const source =
    toml.replace('onGameEnd=["judge"]', 'OnLeave=["judge"]\nonTimeup=["judge"]') +
    `
[[actions]]
id="give"
type="button"
onClick="Give"
perTurn=1
[[actions.inputs]]
name="extra"
type="cards"
min=1
max=1
[[actions.inputs]]
name="target"
type="player"
required=true
[[actions.inputs]]
name="choice"
type="select"
options={fn="Choices"}
required=true
`
  const bundle = fixture(source, {
    deal: `export function onStart():void{deck[0].move(players[0]);deck[0].move(players[0])}
   export function onPlay():void{action.cards[0].move(field);return reject("NG")}`,
    judge: `export function Choices():i32[]{return [2,4]}
   export function Give():void{
    action.group("extra")[0].move(players[action.int("target")])
    if(action.int("choice")==2)return reject("NG")
    assert(BigInt.fromString("9007199254740993")>BigInt.fromString("9007199254740992"))
   }
   export function onPlay():void{}
   export function onResolve():void{}
   export function OnLeave(p:Player):void{assert(false)}
   export function onTimeup():void{deck[0].move(discard);while(true){}}
  `,
  })
  const initial = await request('start', { bundle })
  const [first, second] = initial.hands[0]
  await assert.rejects(() => act(initial, 'play', { cards: { cards: [first.id] } }), /NG/)
  const give = (view, id, target, choice) =>
    act(view, 'give', { cards: { extra: [id] }, values: { target, choice } })
  await assert.rejects(() => give(initial, first.id, 0, 4))
  await assert.rejects(() => give(initial, first.id, 1, 3))
  await assert.rejects(() => give(initial, first.id, 1, 2), /NG/)
  assert.deepEqual((await request('view')).hands, initial.hands)
  const moved = await give(initial, first.id, 1, 4)
  assert.equal(moved.turn, 0)
  assert.equal(moved.hands[1].length, 1)
  assert.equal(moved.actions.find((a) => a.id === 'give').enabled, false)
  await assert.rejects(() => give(moved, second.id, 1, 4))
  const next = await request('timeout')
  assert.equal(next.turn, 1)
  assert.equal(next.discard.length, 0)
  assert.equal(next.actions.find((a) => a.id === 'give').enabled, true)
  assert.deepEqual((await request('leave', { seat: 0 })).ranks, [2, 1])
})

async function withStrategy(id, source) {
  const bundle = example(id)
  bundle.bot = source
  return bundle
}

function deckCards(counts) {
  return Object.fromEntries(
    [...'A23456789TJQK'].flatMap((r) => [...'shdc'].map((s) => [r + s, counts[r + s] ?? 0])),
  )
}

test('the standalone bot validator checks the SDK and both exported signatures', async () => {
  const choose = 'export function choose(l:i32,s:i32):i32{return 0}'
  const buildId = await compileBot(choose)
  assert.equal(await request('validateBot', { buildId }), true)
  await assert.rejects(() => request('validateBot', { buildId, wasm: 'AA==' }))
  for (const [source, error] of [
    ['export function choose():i32{return 0}', /choose/],
    [choose + '\nexport function generate():void{}', /generate/],
  ]) {
    await assert.rejects(() => compileBot(source), error)
  }
})

test('per-turn limits and the original seat’s log survive a trial', async () => {
  const bundle = fixture(
    toml +
      `
[[actions]]
id="take"
type="button"
onClick="Take"
perTurn=1
[[actions]]
id="pass"
type="button"
onClick="Pass"
`,
    {
      deal: `export function onStart():void{}
        export function onPlay():void{return reject()}`,
      judge: `export function Take():void{deck[0].move(currentPlayer);continueTurn()}
        export function Pass():void{nextTurn()}
        export function onPlay():void{}
        export function onResolve():void{}
        export function onGameEnd():void{}`,
      picker: `import {addCandidate, enabled, hasAction, value, afterValue, sample, sampleWith, rejected} from "./sdk"
        export function generate(l:i32,s:i32):void{
          assert(hasAction("take") && !enabled("take"))
          addCandidate('{"id":"take"}')
          addCandidate('{"id":"pass"}')
        }
        function evaluate(i:i32):i32{
          assert(i==1 && afterValue("/log/0/text")=="@take()")
          assert(afterValue("/log/1/text")=="@pass()" && afterValue("/turn")=="1")
          return 42
        }
        export function choose(l:i32,s:i32):i32{
          assert(sample(0,0)==rejected && sampleWith(0,0,evaluate)==rejected)
          assert(sampleWith(1,0,evaluate)==42)
          return 1
        }`,
    },
  )
  const v = await act(await request('start', { bundle }), 'take')
  assert.equal(v.log[0].id, 'take')
  await assert.rejects(() => act(v, 'take'))
  for (const viewer of [1, -1])
    assert.equal((await request('view', { viewer })).log[0].id, undefined)
  const next = await request('bot', { revision: v.revision })
  assert.equal(next.turn, 1)
  assert.equal(next.hands[0].length, 1)
})

test('simulated passes clear the same field as real passes and timeouts', async () => {
  const source = `import {addCandidate,sampleWith,afterSize,afterValue,value,size} from "./sdk"
    export function generate(l:i32,s:i32):void{addCandidate('{"id":"pass"}')}
    function check(i:i32):i32{
      assert(afterValue("/turn")==value("/field/"+(size("/field")-1).toString()+"/seat"))
      return afterSize("/field")
    }
    export function choose(l:i32,s:i32):i32{
      assert(sampleWith(0,0,check)==0)
      return 0
    }`
  for (const id of ['classic', 'standard']) {
    const bundle = await withStrategy(id, source)
    const start = await request('start', { bundle, players: 3, seed: 57 })
    const card = start.hands[start.turn].find((c) => c.card === (id === 'classic' ? '3d' : '2s'))
    const played = await act(start, 'play', { cards: { cards: [card.id] } })
    const waiting = id === 'classic' ? await act(played, 'pass') : await request('timeout')
    const result = await request('bot', { revision: waiting.revision })
    assert.equal(result.field.length, 0)
    assert.equal(result.turn, start.turn)
    if (id === 'classic') {
      const again = await request('undo')
      const higher = again.hands[again.turn].find((c) => '45679TJQK'.includes(c.card[0]))
      const reply = await act(again, 'play', { cards: { cards: [higher.id] } })
      assert.equal(reply.turn, start.turn)
      const end = await request('bot', { revision: reply.revision })
      assert.equal(end.field.length, 0)
      assert.equal(end.turn, again.turn)
    }
  }
})

test('a run with a joker keeps its original strength after triggering revolution', async () => {
  const bundle = await withStrategy(
    'classic',
    `
    import {addCandidate,hand,rank,cardId,afterSize,sampleWith} from "./sdk"
    export function generate(l:i32,s:i32):void{
      const ids=new Array<string>()
      for(let i=0;i<hand();i++)if(rank(i)!=2)ids.push(cardId(i).toString())
      addCandidate('{"id":"play","cards":{"cards":['+ids.join(",")+']}}')
    }
    function evaluate(i:i32):i32{return afterSize("/field")}
    export function choose(l:i32,s:i32):i32{
      assert(sampleWith(0,0,evaluate)==0)
      return 0
    }
  `,
  )
  // 9–Q plus X was scored as 9–K before revolution. The other hand's
  // 8–Q now beats it and clears the field. Scoring both as 8–Q would tie.
  bundle.preset.deck.cards = deckCards({ '2s': 2, '8s': 1, '9s': 2, Ts: 2, Js: 2, Qs: 2 })
  const v = await request('start', { bundle, seed: 25 })
  const ids = v.hands[0].filter((c) => c.card !== '2s').map((c) => c.id)
  const played = await act(v, 'play', { cards: { cards: ids } })
  assert.ok(played.displays.some((d) => d.id === 'revolution'))
  const end = await request('bot', { revision: played.revision })
  assert.equal(end.field.length, 0)
  assert.equal(end.turn, 1)
})

test('book, JSON and random candidates use the declared main cards in the preset base', async () => {
  const bundle = await withStrategy(
    'standard',
    `
    import {startBook,remember,prioritize,addBookCandidates,addCandidate,candidateValue,json,
      used,digit,digits,candidateWidth,matchValue,markGuess,guess,addRandomPlay,param} from "./sdk"
    function check(pattern:string, expected:string, n:i32):void{
      startBook()
      assert(remember(pattern,true)==1 && matchValue(0)==expected)
      prioritize(0,10)
      assert(addBookCandidates(1)==1)
      const other=addCandidate(json(n))
      markGuess(other)
      assert(json(n)==json(other) && guess(other))
      assert(used(n)==used(other) && candidateWidth(n)==candidateWidth(other))
      assert(candidateValue(n)==expected && candidateValue(other)==expected)
      const len=expected=="X"?0:expected.length
      assert(digits(n)==len && digits(other)==len && digit(n,len)==-1 && digit(other,-1)==-1)
      for(let i=0;i<len;i++)assert(digit(n,i)==digit(other,i) && digit(n,i)==expected.charCodeAt(i)-48)
    }
    export function generate(l:i32,s:i32):void {
      check("4=2^2","4",0)
      check("57",param("base")=="10"?"57":"47",2)
      check("X","X",4)
      const r=addRandomPlay(3)
      const copy=addCandidate(json(r))
      assert(candidateValue(r)==candidateValue(copy))
    }
    export function choose(l:i32,s:i32):i32{return 1}
  `,
  )
  for (const base of [10, 2]) {
    bundle.preset.params.base = base
    await request('start', { bundle, seed: 21 })
    assert.equal((await request('bot', { revision: 0 })).log[0].text, '4=2^2')
  }
})

test('a random solo joker has no declaration and can be played', async () => {
  const bundle = await withStrategy(
    'standard',
    `
    import {startBook,addRandomPlay,candidateValue,digits,sample,foul} from "./sdk"
    export function generate(l:i32,s:i32):void{
      startBook()
      const i=addRandomPlay(1)
      assert(candidateValue(i)=="X" && digits(i)==0 && sample(i,0)>foul)
    }
    export function choose(l:i32,s:i32):i32{return 0}
  `,
  )
  bundle.preset.params.handSize = 1
  bundle.preset.deck.cards = deckCards({})
  bundle.preset.deck.jokers = 2
  await request('start', { bundle })
  assert.equal((await request('bot', { revision: 0 })).hands[0].length, 0)
})

test('shortlisting preserves endings and repeated generators report their additions', async () => {
  const bundle = await withStrategy(
    'standard',
    `
    import {startBook,remember,bookBound,shortlist,cover,prioritize,addBookCandidates,
      addFormCandidates,loadBook,count,matches} from "./sdk"
    export function generate(l:i32,s:i32):void{
      startBook()
      bookBound("5")
      assert(remember("7 2")==1 && cover(0)==1)
      assert(shortlist(10)==1 && cover(0)==1)
      prioritize(0,10)
      assert(addBookCandidates(1)==1)
      const delta=addFormCandidates()
      assert(delta>0 && count()==delta+1)
      assert(addFormCandidates()==0 && count()==delta+1)
      startBook()
      const n=loadBook("prime",1)
      assert(n>0 && loadBook("prime",1)==0)
      const extra=loadBook("prime",5)
      assert(matches()==n+extra && loadBook("prime",2)==0)
    }
    export function choose(l:i32,s:i32):i32{return 0}
  `,
  )
  bundle.preset.params.handSize = 2
  await request('start', { bundle, seed: 27 })
  assert.equal((await request('bot', { revision: 0 })).log[0].text, '7')
})

test('draw previews and sampling respect FIFO, shuffled and disabled refills', async () => {
  const bundle = await withStrategy(
    'standard',
    `
    import {startBook,hand,rank,sampleCounts,sampledCount,param,size,value,
      addCandidate,sampleWith,afterValue} from "./sdk"
    export function generate(l:i32,s:i32):void{
      addCandidate('{"id":"pass"}')
      if(size("/deck")>0)return
      const mode=param("refill")
      assert(startBook(true)==(mode=="fifo"?hand()+1:0))
      let fives=0, hits=0
      for(let i=0;i<hand();i++)if(rank(i)==5)fives++
      for(let i=0;i<20;i++){
        sampleCounts(1<<5,true)
        hits+=sampledCount(0)-fives
      }
      if(mode=="shuffle") assert(hits>0 && hits<20)
      else assert(hits==(mode=="fifo"?20:0))
    }
    function check(i:i32):i32{return i32(afterValue("/deck/0")==value("/deck/0"))}
    export function choose(l:i32,s:i32):i32{
      if(size("/deck")>0)assert(sampleWith(0,0,check)==1)
      return 0
    }
  `,
  )
  bundle.preset.params.handSize = 27
  for (const refill of ['none', 'shuffle', 'fifo']) {
    bundle.preset.params.refill = refill
    const initial = await request('start', { bundle, seed: 2 })
    const ids = ['5', '7'].map((r) => initial.hands[0].find((c) => c.card[0] === r).id)
    const cut = await act(initial, 'play', { cards: { cards: ids } })
    assert.equal(cut.deck.length, 0)
    assert.equal((await request('bot', { revision: cut.revision })).turn, 1)
    if (refill === 'fifo') {
      const drawn = await act(await request('undo'), 'draw')
      assert.deepEqual(drawn.deck, ['7c'])
      assert.deepEqual((await request('bot', { revision: drawn.revision })).deck, drawn.deck)
    }
  }
})

test('the final trial scores a partial line or reports rejection before exhaustion', async () => {
  const bundle = await withStrategy(
    'standard',
    `
    import {addCandidate,sample,sampleWith,afterSize,exhausted,rejected} from "./sdk"
    export function generate(l:i32,s:i32):void{
      addCandidate('{"id":"play"}')
      addCandidate('{"id":"pass"}')
    }
    function never(i:i32):i32{assert(false);return 0}
    function lengthAfter(i:i32):i32{return afterSize("/log")}
    export function choose(l:i32,s:i32):i32{
      for(let i=0;i<18+9*l-1;i++) assert(sample(0,0)==rejected)
      if(l%2==1) assert(sampleWith(0,0,never)==rejected)
      else assert(sampleWith(1,3,lengthAfter)==1)
      assert(sample(1,0)==exhausted && sampleWith(1,0,never)==exhausted)
      return 1
    }
  `,
  )
  for (const level of [1, 2, 3, 4, 5]) {
    await request('start', { bundle })
    assert.equal((await request('bot', { revision: 0, level })).turn, 1)
  }
})

test('each strategy from the bot guide builds against the shipped SDK', async () => {
  const examples = [...read('../../docs/bot.md').matchAll(/```ts\n([\s\S]*?)\n```/g)]
  assert.ok(examples.length >= 4)
  for (const [, source] of examples) {
    await request('validateBot', { buildId: await compileBot(source) })
  }
})

test('bot phase errors point to the valid callback', async () => {
  for (const [source, message] of [
    [
      'import {startBook} from "./sdk"; export function choose(l:i32,s:i32):i32{return startBook()}',
      /generate/,
    ],
    [
      'import {submit} from "./sdk"; export function generate(l:i32,s:i32):void{submit("{}")} export function choose(l:i32,s:i32):i32{return 0}',
      /choose/,
    ],
    [
      'import {afterSize} from "./sdk"; export function choose(l:i32,s:i32):i32{return afterSize("/hands")}',
      /sampleWith/,
    ],
    [
      `import {addCandidate,sampleWith} from "./sdk"
       export function generate(l:i32,s:i32):void {addCandidate('{"id":"pass"}')}
       function nested(i:i32):i32 {return sampleWith(i,0,nested)}
       export function choose(l:i32,s:i32):i32 {return sampleWith(0,0,nested)}`,
      /sampleWith の評価中/,
    ],
  ]) {
    const bundle = await withStrategy('standard', source)
    await request('start', { bundle })
    await assert.rejects(() => request('bot', { revision: 0 }), message)
  }
})
