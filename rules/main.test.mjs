import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import assert from 'node:assert/strict'

const module = await WebAssembly.compile(readFileSync(new URL('./official.wasm', import.meta.url)))
function run(facts, params = [0, 1, 1, 1, 1]) {
  const qk = {
    get: (i, j) => Array.isArray(facts[i]) ? facts[i][j] : facts[i] ?? 0,
    param: i => params[i]
  }
  return new WebAssembly.Instance(module, {qk}).exports.rule()
}

test('size, order and declarations are distinct decisions', () => {
  assert.equal(run({0:3, 3:2, 9:1}), 128)
  assert.equal(run({0:2, 3:2, 4:-1, 9:1}), 129)
  assert.equal(run({0:2, 3:2, 4:-1, 5:1, 9:1}), 1)
  assert.equal(run({0:2, 3:2, 4:1, 9:4}), 2)
  assert.equal(run({0:2, 11:1, 14:1}), 1)
})
test('special hands', () => {
  assert.equal(run({0:2, 8:57}), 257)
  assert.equal(run({0:4, 8:1729}), 513)
  assert.equal(run({0:1, 3:1, 12:1, 13:1}), 257)
})
test('classic stair, revolution, 8 cut and spade 3', () => {
  assert.equal(run({0:3, 1:[3,4,6], 2:[2,2,2]}, [1]), 130)
  assert.equal(run({0:5, 1:[4,5,6,7,8], 2:[2,2,2,2,2]}, [1]) & 0xffff, 769)
  assert.equal(run({0:1, 1:[3], 2:[1], 3:1, 22:13}, [1]), 257)
})
