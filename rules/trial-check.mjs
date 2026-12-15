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
    assert.deepEqual(play("seek", { index: 0 }), first);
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
