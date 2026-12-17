// End-to-end contract for the actual compiler, Wasmi host and two shipped presets.
import { readFileSync, readdirSync } from 'node:fs'
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { compile } from '../src/rules/events/compile.js'

const read = (path) => readFileSync(new URL(path, import.meta.url), 'utf8')
const sdk = read('../src/rules/events/sdk.as')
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
  return compile(read(dir + 'preset.toml'), sources, sdk)
}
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
  function deal(wanted) {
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
