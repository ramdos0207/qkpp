// Run after mise run wasm. Only the trusted browser engine is instantiated.
// Loaded named rules are interpreted by Wasmi inside that engine.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { examples } from "../frontend/src/rules/examples.js";

const read = (path) => readFileSync(new URL(path, import.meta.url));
const modules = JSON.parse(read("../frontend/src/rules/builtins.json"));
const binary = new WebAssembly.Module(
  read("../frontend/public/qk_engine.wasm"),
);
const ranks = (hand) =>
  Array.from(hand, (card) => "0A23456789TJQKX".indexOf(card));
function table() {
  const engine = new WebAssembly.Instance(binary).exports;
  return (op, fields = {}) => {
    const request = new TextEncoder().encode(JSON.stringify({ op, ...fields }));
    const ptr = engine.qk_prepare(request.length);
    new Uint8Array(engine.memory.buffer, ptr, request.length).set(request);
    const size = engine.qk_run();
    const output = new Uint8Array(
      engine.memory.buffer,
      engine.qk_result(),
      size,
    );
    const response = JSON.parse(new TextDecoder().decode(output));
    if (response.error) throw new Error(response.error);
    return response.data;
  };
}

test("all bundled rules can be checked and played locally from the browser binary", () => {
  const play = table();
  for (const example of examples) {
    const module = modules.find((m) => m.name === example.name);
    const inspected = play("inspect", {
      module,
      cards: ranks(example.test),
      field: [],
    });
    assert.ok(inspected.flags > 0, example.name);
    if (module === modules[0]) {
      assert.equal(inspected.prior, 1);
      assert.equal(inspected.flags, 128);
    }
    const players = inspected.setup & 4 ? 4 : 2;
    const first = play("start", {
      settings: { modules: [module] },
      players,
      seed: 57,
    });
    const later = play("auto", { count: 3, level: 3 });
    assert.ok(later.view.log.length > 0, example.name);
    // Seeking preserves a redo path until the first new action.
    assert.deepEqual(play("seek", { index: 0 }), {
      ...first,
      length: later.view.log.length,
    });
    assert.deepEqual(play("seek", { index: later.view.log.length }), later);
    play("seek", { index: 0 });
    assert.deepEqual(play("auto", { count: 3, level: 3 }), later);
  }
});

test("browser binary rejects changed bytes and stale moves without resetting the table", () => {
  const play = table();
  const first = play("start", { settings: {}, players: 2, seed: 57 });
  const module = { ...modules[0], hash: "0".repeat(64) };
  assert.throws(() => play("inspect", { module, cards: [2], field: [] }));
  assert.throws(() => play("action", { index: 6, action: { type: "pass" } }));
  assert.deepEqual(play("seek", { index: 0 }), first);
  assert.ok(
    play("spectate")
      .hands.flat()
      .every((card) => card === "?"),
  );
  assert.ok(Array.isArray(play("hints")));
});

test("editor history records a suit lock and its trick boundary", () => {
  const play = table();
  const module = modules.find((m) => m.name === "同じマークで縛り");
  const sample = {
    action: { type: "play", cards: ["7h"] },
    field: { seat: 1, cards: ["5s"], value: "5" },
    drew: false,
    revolution: false,
    hand: 3,
    remaining: 5,
    history: [
      { seat: 0, cards: ["3s"] },
      { seat: 1, cards: ["5s"] },
    ],
  };
  const inspect = () => play("inspectTurn", { module, sample, players: 2 });
  assert.equal(inspect().flags, 128);
  const result = play("compare", {
    settings: { modules: [module] },
    players: 2,
    samples: [sample],
  });
  assert.deepEqual(result[0].map((r) => r.flags), [1, 1, 128]);
  sample.history[0].clear = true;
  assert.equal(inspect().flags, 1);
  sample.history[0].cards = ["?"];
  assert.throws(inspect);
  sample.history = Array(9).fill({ seat: 0, cards: ["2s"] });
  assert.throws(inspect);
});

test("a nonzero sample seat owns the cards used in a history rule", () => {
  const play = table();
  const module = modules.find((m) => m.name === "前の場の札を封じる");
  const sample = {
    action: { type: "play", cards: ["5s"] },
    turn: 1,
    drew: false,
    revolution: false,
    hand: 1,
    remaining: 5,
    history: [{ seat: 0, cards: ["5h"], clear: true }],
  };
  for (const trace of [false, true]) {
    const inspect = () =>
      play("inspectTurn", { module, sample, players: 2, trace });
    assert.equal(inspect().flags, 1);
    sample.hand = 2;
    assert.equal(inspect().flags, 128);
    sample.hand = 1;
    sample.turn = 2;
    assert.throws(inspect);
    sample.turn = 1;
  }
});

test("editor, trial, rewind and spectator agree on an extra draw", () => {
  const play = table();
  const module = modules.find((m) => m.name === "次の人が2枚引く");
  const sample = {
    action: { type: "play", cards: ["2s"] },
    turn: 2,
    drew: false,
    revolution: false,
    hand: 2,
    remaining: 1,
  };
  const inspect = () =>
    play("inspectTurn", { module, sample, players: 3, trace: true });
  const settings = { modules: [module] };
  const compare = () =>
    play("compare", { settings, players: 3, samples: [sample], trace: true })[0];
  for (const row of [inspect(), compare().at(-1)]) {
    assert.equal(row.drawTo, 0);
    assert.equal(row.drawRequested, 2);
    assert.equal(row.drawCount, 1);
    assert.equal(row.trace.at(-1).drawCount, 1);
    assert.ok(row.trace.at(-1).reads.includes("param(1) → 2"));
    assert.equal(row.trace.at(-2).reads, undefined);
  }
  sample.remaining = 0;
  const empty = inspect();
  assert.equal(empty.drawTo, 0);
  assert.equal(empty.drawRequested, 2);
  assert.equal(empty.drawCount, undefined);
  const opening = play("position", {
    settings,
    hands: [["4h"], ["Qs"], ["2s", "7d"]],
    deck: ["9c"],
    turn: 2,
    revolution: false,
    seed: 19,
  });
  const after = play("action", { index: 0, action: sample.action });
  assert.equal(after.view.log[0].drawCount, 1);
  const debug = play("inspectPlay", { index: 0 });
  assert.ok(debug.trace.at(-1).reads.includes("get(6, 0) → 2"));
  assert.ok(debug.trace.at(-1).reads.includes("param(1) → 2"));
  const spectator = play("spectate");
  assert.equal(spectator.log[0].drawTo, 0);
  assert.ok(!JSON.stringify(spectator).includes("reads"));
  assert.deepEqual(spectator.hands[0], ["?", "?"]);
  assert.ok(!JSON.stringify(spectator).includes("9c"));
  assert.deepEqual(play("seek", { index: 0 }), { ...opening, length: 1 });
  assert.deepEqual(play("action", { index: 0, action: sample.action }), after);
});

test("a traced hand lists the distinct host reads for each individual hook", () => {
  const play = table();
  const inspect = (name, cards, trace = true) =>
    play("inspectTurn", {
      module: modules.find((m) => m.name === name),
      players: 2,
      sample: {
        action: { type: "play", cards },
        hand: cards.length + 1,
        drew: false,
        revolution: false,
        remaining: 10,
      },
      trace,
    });
  const first = inspect("指定した並びで場流し", ["As", "Ah", "3d"]);
  const last = first.trace.at(-1);
  assert.ok(last.reads.includes("param(0) → 3"));
  assert.ok(last.reads.includes("card(0, 2) → 3"));
  assert.ok(first.trace.slice(0, -1).every((t) => !t.reads));
  const twin = inspect("双子素数縛り", ["5s", "9s"]);
  assert.deepEqual(twin.trace.at(-1).reads, [
    "get(9, 0) → 1",
    "primeOffset(-2) → 0",
    "primeOffset(2) → 1",
  ]);
  const penalty = inspect("誤宣言で半分引く", ["4s", "6s"]);
  assert.deepEqual(penalty.trace.at(-1).reads, ["get(47, 0) → 2"]);
  const noop = inspect("次の人が2枚引く", ["7s"]);
  assert.equal(noop.drawTo, undefined);
  assert.ok(noop.trace.at(-1).reads.includes("get(1, 0) → 7"));
  const views = inspect("観戦者には手札を伏せる", ["7s"]);
  assert.deepEqual(views.hookReads, [
    { hook: "conceal", module: 0, reads: ["get(31, 0) → 0"] },
    { hook: "conceal(spectator)", module: 0, reads: ["get(31, 0) → -1"] },
  ]);
  const quiet = inspect("観戦者には手札を伏せる", ["7s"], false);
  assert.equal(quiet.trace, undefined);
  assert.equal(quiet.hookReads, undefined);
  assert.equal(quiet.flags, views.flags);
  assert.equal(quiet.spectator, views.spectator);
  const long = inspect("倍数で特殊役", Array(18).fill("3s")).trace.at(-1);
  assert.equal(long.reads.length, 16);
  assert.equal(new Set(long.reads).size, 16);
  assert.equal(long.readsTruncated, true);
});
