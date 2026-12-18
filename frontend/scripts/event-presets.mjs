// End-to-end contract for the actual compiler, Wasmi host and shipped presets.
import { readFileSync, readdirSync } from 'node:fs'
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { compile } from '../src/rules/events/compile.js'
import { compileBot } from '../src/rules/events/compile-bot.js'
import { playSeries, summarize } from '../src/rules/events/trial-bots.ts'
import { example as project, titles, versions } from '../src/rules/events/catalog.js'

const read = (path) => readFileSync(new URL(path, import.meta.url), 'utf8')
const sdk = read('../src/rules/events/sdk.as')
const botSdk = read('../../rules/bots/sdk.ts')
const {
  instance: { exports: engine },
} = await WebAssembly.instantiate(
  readFileSync(new URL('../public/qk_engine.wasm', import.meta.url)),
)
function request(op, data = {}) {
  const input = Buffer.from(JSON.stringify({ op: 'events.' + op, ...data }))
  const address = engine.qk_prepare(input.length)
  new Uint8Array(engine.memory.buffer, address, input.length).set(input)
  const len = engine.qk_run()
  const response = JSON.parse(Buffer.from(engine.memory.buffer, engine.qk_result(), len).toString())
  if (response.error) throw Error(response.error)
  return response.data
}
const act = (view, id, input = {}) =>
  request('act', { revision: view.revision, input: { id, ...input } })
async function example(id) {
  const dir = '../../rules/presets/' + id + '/'
  const sources = Object.fromEntries(
    readdirSync(new URL(dir, import.meta.url))
      .filter((f) => f.endsWith('.ts'))
      .map((f) => [f.slice(0, -3), read(dir + f)]),
  )
  return compile(read(dir + 'preset.toml'), sources, sdk, botSdk)
}
test('every preset version includes an editable strategy that can play a renamed copy', async () => {
  const dir = '../../rules/presets/'
  const files = Object.fromEntries(
    readdirSync(new URL(dir, import.meta.url), { recursive: true })
      .filter((f) => /\.(ts|toml)$/.test(f))
      .map((f) => ['/' + f, read(dir + f)]),
  )
  const catalog = JSON.parse(read('../../rules/events.json'))
  for (const id of Object.keys(titles)) {
    for (const version of versions(id)) {
      const { toml, sources } = project(id, files, version)
      const bundle = await compile(toml, sources, sdk, botSdk)
      assert.ok(bundle.botWasm, id)
      assert.match(sources[bundle.preset.bot.source], /export function choose/)
      if (version === versions(id)[0]) assert.equal(bundle.botWasm, catalog[id].botWasm)
      bundle.preset.name = 'コピー'
      const start = request('start', { bundle, players: 2, seed: 11 })
      assert.equal(start.hasBot, true, id)
      const turn = request('bot', { revision: start.revision })
      assert.equal(turn.revision, 1, id)
      if (id === 'minimal') assert.equal(turn.hands[0].length, 0)
      const undo = request('undo')
      const retry = request('bot', { revision: undo.revision })
      assert.deepEqual(retry.hands, turn.hands, id)
      assert.deepEqual(retry.field, turn.field, id)
    }
  }

  // Changing the strategy's scoring produces new bytecode. The browser
  // still needs enough fuel to match the full book against hands with X.
  const { toml, sources } = project('standard', files)
  sources.strategy = sources.strategy.replace('use * 90', 'use * 95')
  const edited = await compile(toml, sources, sdk, botSdk)
  assert.notEqual(edited.botWasm, catalog.standard.botWasm)
  for (const seed of [1, 2, 3, 11, 57, 1729]) {
    request('start', { bundle: edited, players: 2, seed })
    assert.equal(request('bot', { revision: 0, seed }).revision, 1)
  }
})
test('trial opponents use their own view, level and seed, independent of the viewer', async () => {
  const { minimal: bundle } = JSON.parse(read('../../rules/events.json'))
  const seed = 57
  const first = request('start', { bundle, players: 2, seed, viewer: 1 })
  assert.ok(first.hands[0].every((c) => c.card === '?'))
  assert.ok(first.hands[1].every((c) => c.id !== null))
  const spectator = request('view', { bots: [true, false] })
  assert.ok(spectator.hands.flat().every((c) => c.card === '?'))
  assert.throws(() => request('reference', { wasm: 'broken' }))
  const bot = { revision: 0, seed, reference: true, level: 5, viewer: 1 }
  assert.throws(() => request('bot', bot), /比較用bot/)
  const wasm = await compileBot(
    `
    import { addCandidate, cardId, localBotsOnly, value } from "./sdk"
    export function generate(level:i32, seed:i32):void {
      if (value("/hands/1/0/card") != "?" || localBotsOnly()) return
      if (seed == 57 && level == 5)
        addCandidate('{"id":"play","cards":{"cards":[' + cardId(0).toString() + ']}}')
    }
    export function choose(level:i32, seed:i32):i32 { return 0 }
  `,
    botSdk,
  )
  request('reference', { wasm })
  for (const level of [0, 1, 6]) assert.throws(() => request('bot', { ...bot, level }))
  assert.throws(() => request('bot', { ...bot, seed: 58 }))
  const second = request('bot', bot)
  assert.equal(second.turn, 1)
  assert.equal(second.hands[0].length, first.hands[0].length - 1)
  assert.throws(() => request('bot', bot))
  assert.deepEqual(request('undo', { viewer: 1 }).hands, first.hands)
  assert.deepEqual(request('bot', bot), second)
  assert.deepEqual(request('bot', { revision: 1, seed }).ranks, [2, 1])
  assert.deepEqual(request('restart', { seed, viewer: 1 }), first)
  assert.deepEqual(request('bot', bot), second)
  request('start', { bundle, players: 2, seed })
  assert.throws(() => request('bot', bot), /比較用bot/)
})

test('bot series rotates entrants over independent deals and counts complete rotations only', async () => {
  const { minimal: bundle } = JSON.parse(read('../../rules/events.json'))
  const wasm = await compileBot(
    `
    import { addCandidate, cardId, localBotsOnly } from "./sdk"
    export function generate(level:i32, seed:i32):void {
      if (level == 2 && localBotsOnly())
        addCandidate('{"id":"play","cards":{"cards":[' + cardId(0).toString() + ']}}')
    }
    export function choose(level:i32, seed:i32):i32 { return 0 }
  `,
    botSdk,
  )
  const seats = [
    { kind: 'reference', level: 2 },
    { kind: 'current', level: 3 },
  ]
  const run = ({ op, ...input }) => request(op.slice(7), input)
  function play(seats, limit) {
    const plan = { seats, seed: 37, deals: 2, limit }
    const initial = request('start', {
      bundle,
      players: seats.length,
      seed: plan.seed,
      batch: true,
    })
    assert.deepEqual(initial, { turn: 0, revision: 0, ranks: [] })
    request('reference', { wasm })
    const games = []
    playSeries(run, initial, plan, ({ game }) => game && games.push(game))
    return games
  }
  const games = play(seats, 2)
  assert.deepEqual(
    games.map((g) => [g.seed, g.rotation, g.moves, ...g.ranks]),
    [
      [37, 0, 2, 2, 1],
      [37, 1, 1, 2, 1],
      [38, 0, 2, 2, 1],
      [38, 1, 1, 2, 1],
    ],
  )
  assert.deepEqual(play(seats, 2), games)
  assert.deepEqual(summarize(games, seats).pairs, { first: 0, second: 2, tied: 0 })
  assert.deepEqual(summarize(play([seats[1], seats[1]], 2), seats).pairs, {
    first: 0,
    second: 0,
    tied: 2,
  })
  assert.equal(summarize(games.slice(0, 3), seats).count, 2)
  const limited = summarize(play(seats, 1), seats)
  assert.equal(limited.count, 0)
  assert.equal(limited.cutoffs, 2)
  assert.equal(limited.results[1].rate, '—')
  const three = [...seats, seats[1]]
  const results = summarize(play(three, 3), three)
  assert.equal(results.count, 6)
  assert.deepEqual(
    results.results.map((p) => p.wins),
    [0, 4, 2],
  )
  assert.equal(results.results[0].average, '3.00')
  assert.equal(results.results[1].rate, '66.7%')
})

test('doubt hides the play, restores the exact position, rejects stale, hidden and duplicate inputs', async () => {
  const bundle = await example('doubt')
  const opening = request('start', { bundle, players: 3 })
  const [{ id, card }] = opening.hands[0]
  const input = { cards: { cards: [id] } }
  assert.throws(() => act(opening, 'doubt'))
  assert.throws(() => act(opening, 'play', { cards: { cards: [id, id] } }))
  const hidden = act(opening, 'play', input)
  assert.equal(hidden.field[0].cards[0], '?')
  assert.equal(request('view', { viewer: -1 }).field[0].cards[0], '?')
  assert.equal(request('view', { viewer: 0 }).field[0].cards[0], card)
  assert.throws(() => act(opening, 'pass'))
  assert.throws(() => act(hidden, 'collect'))
  const open = act(hidden, 'doubt')
  assert.equal(open.field[0].cards[0], card)
  assert.equal(open.turn, card[0] === 'A' ? 1 : 0)
  assert.deepEqual(request('undo').field, hidden.field)
  assert.deepEqual(request('redo').field, open.field)
  const collected = request('timeout')
  assert.equal(collected.field.length, 0)
  assert.equal(collected.hands.flat().length, 52)
  assert.equal(collected.turn, 1 - open.turn)
  assert.equal(collected.displays.find((d) => d.id === 'nextRank').value, '2')
})
test('doubt asks only the current checker and identifies the original claim after a pass', async () => {
  const bundle = await example('doubt')
  const display = (view, id) => view.displays.find((d) => d.id === id)
  const opening = request('start', { bundle, players: 3, seed: 57 })
  const first = request('timeout')
  assert.equal(first.turn, 1)
  assert.equal(request('view', { viewer: 0 }).field[0].cards[0], opening.hands[0][0].card)
  const second = act(first, 'pass')
  assert.equal(second.turn, 2)
  for (const viewer of [-1, 0, 1, 2]) {
    const view = request('view', { viewer })
    assert.equal(display(view, 'claim').label, '席1の宣言')
    assert.equal(display(view, 'claim').value, 'A')
    assert.equal(!!display(view, 'question'), viewer === 2)
    assert.deepEqual(
      view.actions.map((a) => a.id),
      viewer === 2 ? ['doubt', 'pass'] : [],
    )
  }
  const next = request('timeout')
  assert.equal(next.turn, 1)
  assert.equal(display(next, 'nextRank').value, '2')
  for (const honest of [true, false]) {
    const { id, card } = next.hands[1].find((c) => (c.card[0] === '2') === honest)
    const check = act(next, 'play', { cards: { cards: [id] } })
    const open = act(act(check, 'pass'), 'doubt')
    const loser = honest ? 0 : 1
    assert.equal(open.turn, loser)
    assert.equal(display(open, 'result').value, honest ? 'ダウト失敗' : 'ダウト成功')
    const observer = request('view', { viewer: -1 })
    assert.deepEqual(
      observer.field.map((row) => row.cards),
      [['?'], [card]],
    )
    assert.equal(request('view', { viewer: 0 }).field[0].cards[0], opening.hands[0][0].card)
    assert.equal(observer.log[check.revision - 1].text, '宣言(2)')
    assert.equal(display(observer, 'claim').label, '席2の宣言')
    assert.equal(display(observer, 'collector').value, `席${loser + 1}が場札2枚を引き取ります。`)
    const collected = act(open, 'collect')
    assert.equal(collected.turn, 1 - loser)
    assert.equal(collected.hands[loser].length, check.hands[loser].length + 2)
    assert.equal(display(collected, 'nextRank').value, '3')
    assert.deepEqual(collected.field, [])
    for (let i = collected.revision; i > next.revision; i--) request('undo')
  }
})
test('doubt advances one rank per face-down card across collections, departures and K', async () => {
  const bundle = await example('doubt')
  let view = request('start', { bundle, players: 4 })
  for (const rank of ['A', '2', '3', '4', '5', '6', '7', '8', '9', '10', 'J', 'Q', 'K', 'A']) {
    assert.equal(view.displays.find((d) => d.id === 'nextRank').value, rank)
    const actor = view.turn
    const card = view.hands[actor].find((c) => c.card[0] !== (rank === '10' ? 'T' : rank))
    const check = act(view, 'play', { cards: { cards: [card.id] } })
    assert.equal(check.log.at(-1).text, `宣言(${rank})`)
    const open = act(check, 'doubt')
    assert.equal(open.log.at(-1).text, 'ダウト成功')
    assert.equal(open.turn, actor)
    view = rank === '2' ? request('leave', { seat: actor }) : act(open, 'collect')
    assert.equal(view.turn, check.turn)
    assert.deepEqual(view.field, [])
  }
  assert.deepEqual(view.discard, ['?'])
  assert.equal(request('undo').displays.find((d) => d.id === 'claim').value, 'A')
  assert.equal(request('redo').displays.find((d) => d.id === 'nextRank').value, '2')
})
test('the doubt bot plays an honest ace and catches a provable bluff in a three-seat game', async () => {
  const bundle = await example('doubt')
  const honest = request('start', { bundle, players: 3, seed: 0 })
  assert.ok(honest.hands[0].some((c) => c.card[0] === 'A'))
  request('bot', { revision: honest.revision })
  assert.equal(request('view', { viewer: 0 }).field[0].cards[0][0], 'A')

  const bluff = request('start', { bundle, players: 3, seed: 26 })
  const check = request('bot', { revision: bluff.revision })
  assert.equal(check.field[0].cards[0], '?')
  assert.equal(check.hands[1].filter((c) => c.card[0] === 'A').length, 4)
  const reveal = request('bot', { revision: check.revision })
  assert.equal(reveal.log.at(-1).text, 'ダウト成功')
  const next = request('bot', { revision: reveal.revision })
  assert.equal(next.turn, 1)
  assert.equal(next.displays.find((d) => d.id === 'nextRank').value, '2')
})
test('doubt waits for the last card to be settled and stops prompting after the game', async () => {
  const bundle = await example('doubt')
  // Deal a single card to each seat to exercise all three endings.
  for (const rank of ['A', '5']) {
    bundle.preset.deck.cards = Object.fromEntries(
      Array.from('A23456789TJQK').flatMap((r) =>
        Array.from('shdc', (s) => [r + s, r === rank && s !== 'c' ? 1 : 0]),
      ),
    )
    const start = request('start', { bundle, players: 3 })
    const check = act(start, 'play', { cards: { cards: [start.hands[0][0].id] } })
    const last = act(check, 'pass')
    assert.equal(last.hands[0].length, 0)
    assert.deepEqual(last.ranks, [])
    const passed = act(last, 'pass')
    assert.deepEqual(passed.ranks, [1, 2, 2])
    assert.deepEqual(passed.displays, [])
    // The last checker must challenge a play that would otherwise win.
    const open = request('bot', { revision: request('undo').revision })
    assert.ok(open.actions.some((a) => a.id === 'collect'))
    assert.deepEqual(open.ranks, [])
    const taken = request('timeout')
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
function dealWith(bundle, wanted) {
  for (let seed = 0; seed < 500; seed++) {
    const start = request('start', { bundle, seed })
    const hand = start.hands[0].slice(),
      ids = []
    for (const name of wanted) {
      const i = hand.findIndex((c) => c.card[0] === name)
      if (i < 0) break
      ids.push(hand.splice(i, 1)[0].id)
    }
    if (ids.length === wanted.length) return { start, ids }
  }
  throw Error('no matching seed')
}
test('a copied composite strategy can shed its face cards and finish with legal equations', () => {
  const { composite: bundle } = JSON.parse(read('../../rules/events.json'))
  bundle.preset.name = '合成数のコピー'
  for (const seed of [11, 57, 1729]) {
    let view = request('start', { bundle, players: 2, seed })
    while (!view.ranks.length && view.revision < 180) {
      view = request('bot', { revision: view.revision, seed })
      assert.doesNotMatch(view.log.at(-1).text, /,P\(/)
    }
    assert.equal(view.ranks.length, 2, 'seed ' + seed)
  }
})
test('composite requires an equation except for X, 57 and 1729', () => {
  const { composite: bundle } = JSON.parse(read('../../rules/events.json'))
  const deal = (wanted) => dealWith(bundle, wanted)
  for (const rank of ['7', '6']) {
    const { start, ids } = deal(rank)
    const foul = act(start, 'play', { cards: { cards: ids } })
    assert.deepEqual(foul.field, [])
    assert.equal(foul.hands[0].length, 12)
    assert.equal(foul.log[0].text, rank + ',P(?)')
  }
  const { start, ids } = deal('623')
  const play = act(start, 'play', {
    cards: { cards: [ids[0]], 'factors.0.base': [ids[1]], 'factors.1.base': [ids[2]] },
    rows: { factors: 2 },
  })
  assert.equal(play.log[0].text, '6=2*3')
  assert.equal(play.field[0].cards.length, 1)
  assert.equal(play.discard.length, 2)
  for (const cards of ['X', '57', 'A729']) {
    const { start, ids } = deal(cards)
    const result = act(start, 'play', { cards: { cards: ids } })
    assert.equal(result.log[0].text, cards)
    assert.equal(
      result.displays.some((d) => d.id === 'revolution'),
      cards === 'A729',
    )
    assert.equal(result.field.length, cards === 'A729' ? 1 : 0)
  }
})
test('prime compares, cuts, recycles, declares X and checks repeated factors', async () => {
  const bundle = await example('prime')
  const initial = request('start', { bundle, players: 5 })
  assert.equal(initial.deck.length, 108 - 55)
  assert.equal(initial.hands[0].length, 11)
  const drawn = act(initial, 'draw')
  assert.equal(drawn.hands[0].length, 12)
  assert.throws(() => act(drawn, 'draw'))
  const passed = request('timeout')
  assert.equal(passed.log[0].text, 'D(?)')
  assert.equal(passed.log[1].text, '% timeout')
  bundle.preset.params.handSize = 27
  const deal = (wanted) => dealWith(bundle, wanted)
  const { start, ids } = deal('5222A3')
  const form = {
    cards: {
      cards: ids.slice(0, 2),
      'factors.0.base': [ids[2]],
      'factors.0.exponent': [ids[3]],
      'factors.1.base': ids.slice(4),
    },
    rows: { factors: 2 },
  }
  const accepted = act(start, 'play', form)
  assert.equal(accepted.log[0].text, '52=2^2*A3')
  assert.equal(accepted.field[0].cards.length, 2)
  assert.equal(accepted.discard.length, 4)
  const refilled = act(accepted, 'draw')
  assert.deepEqual(refilled.deck, accepted.discard.slice(1))
  const card = refilled.hands[1][0]
  assert.throws(() => act(refilled, 'play', { cards: { cards: [card.id] } }))
  assert.equal(request('view').revision, 2)
  const cut = deal('57')
  const fresh = act(cut.start, 'play', { cards: { cards: cut.ids } })
  assert.equal(fresh.turn, 0)
  assert.equal(fresh.turnNumber, 2)
  assert.deepEqual(fresh.field, [])
  assert.equal(fresh.discard.length, 2)
  const rev = deal('A729')
  assert(
    act(rev.start, 'play', { cards: { cards: rev.ids } }).displays.some(
      (x) => x.id === 'revolution',
    ),
  )
  const joker = deal('X7')
  for (const d of [undefined, 0, 14]) {
    assert.throws(() =>
      act(joker.start, 'play', {
        cards: { cards: joker.ids },
        declarations: { [joker.ids[0]]: d },
      }),
    )
  }
  const good = act(joker.start, 'play', {
    cards: { cards: joker.ids },
    declarations: { [joker.ids[0]]: 5 },
  })
  assert.equal(good.log[0].text, 'X7|X=5')
  const foul = deal('99')
  const penalty = act(foul.start, 'play', { cards: { cards: foul.ids } })
  assert.equal(penalty.hands[0].length, 27)
  for (const viewer of [-1, 0, 1]) assert.equal(request('view', { viewer }).log[0].text, '99,P()')
  assert.deepEqual(
    penalty.hands[0].filter((c) => c.card !== '?').map((c) => c.card[0]),
    ['9', '9'],
  )
  bundle.preset.params.handSize = 11
  const wrong = deal('823')
  const wrongInput = {
    cards: { cards: [wrong.ids[0]], 'factors.0.base': wrong.ids.slice(1) },
    rows: { factors: 1 },
  }
  act(wrong.start, 'play', wrongInput)
  for (const viewer of [1, -1]) {
    const v = request('view', { viewer })
    assert.equal(v.log[0].text, '8=23,P(???)')
    assert.equal(v.hands[0].filter((c) => c.card !== '?').length, 3)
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
test('a preset can supply a bot for its own action using only the seat view', async () => {
  const source =
    toml +
    `
[bot]
source="picker"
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
  await assert.rejects(compile(source, rules, sdk, botSdk), /source/)
  const picker = `import { hasAction, display, size, value, submit } from "./sdk"
    export function choose(level:i32, seed:i32):i32 {
      if (!hasAction("selectPrize") || size("/hands/1") != 1 ||
          value("/hands/1/0/card") != "?" || value("/hands/1/0/id") != "") return -1
      return submit('{"id":"selectPrize","values":{"prize":' + display("state") + '}}')
    }`
  const bundle = await compile(source, { ...rules, picker }, sdk, botSdk)
  assert.throws(() => request('validate', { bundle: { ...bundle, botWasm: bundle.wasm } }))
  const initial = request('start', { bundle })
  assert.equal(initial.hasBot, true)
  assert.throws(() => request('bot', { revision: 1 }))
  const played = request('bot', { revision: initial.revision })
  assert.deepEqual(played.ranks, [1, 2])
  assert.deepEqual(request('undo').ranks, [])
  assert.deepEqual(request('redo').ranks, played.ranks)
})
test('a custom game can rank book matches, plan a finish and count sampled ranks', async () => {
  const bundle = await compile(
    toml + '\n[bot]\nsource="picker"\n',
    {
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
        matches, matchWidth, count, plan, sampleCounts, sampledCount, value, shortlist } from "./sdk"
      export function generate(level:i32, seed:i32):void {
        assert(startBook() == 3)
        const symbols = "0A23456789TJQKX"
        const pair = symbols.charAt(rank(0)) + symbols.charAt(rank(1))
        remember(pair + " " + symbols.charAt(rank(2)))
        assert(matches() == 2 && matchWidth(0) == 2 && matchCardId(0, 0) == cardId(0))
        assert(cover(0) == 1 && cover(0, 0) == -1 && cover(0, 1) == 1)
        prioritize(0, level * 10)
        prioritize(1, 1)
        assert(addBookCandidates(2) == 2)
        assert(shortlist(1, 2) == 1 && cover(0) == 1)
        assert(startBook(true) == 0 && matches() == 0)
      }
      export function choose(level:i32, seed:i32):i32 {
        assert(count() == 2 && plan(0) == level * 10 && plan(1) == 1)
        sampleCounts(0x7ffe)
        assert(sampledCount(0) == 3 && sampledCount(1) == 1)
        assert(value("/hands/1/0/card") == "?")
        return 0
      }`,
    },
    sdk,
    botSdk,
  )
  const initial = request('start', { bundle })
  const played = request('bot', { revision: initial.revision })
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
[bot]
source="picker"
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
  const bundle = await compile(
    source,
    {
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
    },
    sdk,
    botSdk,
  )
  const initial = request('start', { bundle })
  const played = request('bot', { revision: initial.revision })
  assert.equal(played.revision, initial.revision + 1)
  assert.equal(played.turn, 1)
  assert.deepEqual(
    played.hands.map((cards) => cards.length),
    [3, 1],
  )
  assert.deepEqual(request('undo').hands, initial.hands)
})
test('skipped handlers roll back; completed games are visible before onGameEnd; series can end', async () => {
  const bundle = await compile(
    toml,
    {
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
    },
    sdk,
  )
  let view = request('start', { bundle })
  assert.equal(view.displays[0].value, '初局')
  for (let i = 0; i < 2; i++) {
    if (i) view = request('next', { seed: 171 })
    if (i) assert.equal(view.displays[0].value, '勝ち')
    view = act(view, 'play', { cards: { cards: [view.hands[0][0].id] } })
    assert.equal(view.discard.length, 0)
    assert.equal(view.field.length, 1)
    assert.deepEqual(view.ranks, [1, 2])
  }
  assert.deepEqual(view.seriesRanks, [1, 2])
  assert.throws(() => request('next'))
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
  const bundle = await compile(
    source,
    {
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
    },
    sdk,
  )
  const initial = request('start', { bundle })
  const [first, second] = initial.hands[0]
  assert.throws(() => act(initial, 'play', { cards: { cards: [first.id] } }), /NG/)
  const give = (view, id, target, choice) =>
    act(view, 'give', { cards: { extra: [id] }, values: { target, choice } })
  assert.throws(() => give(initial, first.id, 0, 4))
  assert.throws(() => give(initial, first.id, 1, 3))
  assert.throws(() => give(initial, first.id, 1, 2), /NG/)
  assert.deepEqual(request('view').hands, initial.hands)
  const moved = give(initial, first.id, 1, 4)
  assert.equal(moved.turn, 0)
  assert.equal(moved.hands[1].length, 1)
  assert.equal(moved.actions.find((a) => a.id === 'give').enabled, false)
  assert.throws(() => give(moved, second.id, 1, 4))
  const next = request('timeout')
  assert.equal(next.turn, 1)
  assert.equal(next.discard.length, 0)
  assert.equal(next.actions.find((a) => a.id === 'give').enabled, true)
  assert.deepEqual(request('leave', { seat: 0 }).ranks, [2, 1])
})
