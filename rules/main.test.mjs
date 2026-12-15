import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import assert from 'node:assert/strict'

const module = await WebAssembly.compile(readFileSync(new URL('./official.wasm', import.meta.url)))
function run(facts, params = [0, 1, 1, 1, 1], fn = 'rule') {
  const qk = {
    get: (i, j) => Array.isArray(facts[i]) ? facts[i][j] : facts[i] ?? 0,
    param: i => params[i]
  }
  return new WebAssembly.Instance(module, {qk}).exports[fn]()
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
  assert.equal(run({0:1, 12:1}), 257)
  assert.equal(run({0:1, 3:1, 12:1}), 257)
  assert.equal(run({0:1, 3:1, 12:1, 13:1}), 257)
  assert.equal(run({0:1, 3:2, 12:1}), 128)
})
test('classic stair, revolution, 8 cut and spade 3', () => {
  assert.equal(run({0:3, 1:[3,4,6], 2:[2,2,2]}, [1]), 130)
  assert.equal(run({0:5, 1:[4,5,6,7,8], 2:[2,2,2,2,2]}, [1]) & 0xffff, 769)
  assert.equal(run({0:1, 1:[3], 2:[1], 3:1, 22:13}, [1]), 257)
})

function policy(query, args, options={}) {
  const params = {0:0, 5:11, 6:0, 7:1, 8:-1, 9:0, 10:0, 11:0, 12:2, ...options}
  return run({27:query, 28:args}, params, 'policy')
}

test('official setup and recycling decisions', () => {
  assert.equal(policy(0,[9,54,99]), 3)
  assert.equal(policy(0,[4,42,44]), 2)
  assert.equal(policy(1,[]),11)
  assert.equal(policy(1,[],{0:1}),0)
  assert.equal(policy(2,[2,3],{0:1}),3)
  assert.equal(policy(2,[2,-1],{0:1}),2)
  assert.equal(policy(3,[0,4],{0:1}),2)
  assert.equal(policy(3,[1,4],{0:1}),1)
  assert.equal(policy(4,[0,0,1]),1)
  for (const args of [[1,0,1],[0,1,1],[0,0,0]]) assert.equal(policy(4,args),0)
  assert.equal(policy(5,[9]),9)
  assert.equal(policy(5,[9],{8:1}),1)
  assert.equal(policy(6,[]),1)
  assert.equal(policy(6,[],{0:1}),0)
  assert.equal(policy(12,[0]),2)
  assert.equal(policy(12,[4]),4)
  assert.equal(policy(13,[3]),0)
  assert.equal(policy(13,[1]),11)
  assert.equal(policy(13,[2]),12)
  assert.equal(policy(13,[14]),13)
})

test('table effects, safe visibility and optional actions', () => {
  assert.equal(policy(7,[256,0]),1)
  assert.equal(policy(7,[0,0]),0)
  assert.equal(policy(7,[0,1]),1)
  assert.equal(policy(8,[1024|2048],{9:1}),7)
  assert.equal(policy(9,[0]),0)
  assert.equal(policy(9,[0],{11:1}),1)
  assert.equal(policy(9,[1]),2)
  assert.equal(policy(10,[2,0,0,0,0]),0)
  assert.equal(policy(10,[2,1,0,1,0]),2)
  assert.equal(policy(10,[2,0,8192,0,0]),1)
  assert.equal(policy(11,[1,0,96]),0)
  assert.equal(policy(11,[2,0,96]),96)
  assert.equal(policy(11,[2,1,96]),0)
})

test('early finish is optional and distinct from claiming victory', () => {
  assert.equal(policy(14,[1,1,3,2,1]),0)
  assert.equal(policy(14,[1,1,3,2,1],{13:1<<20}),1)
  assert.equal(policy(14,[0,1,3,3,2],{13:1<<20}),0)
  assert.equal(policy(10,[3,0,1<<29,0,0]),1)
})

test('additional operations choose the transfer direction and minimum hand', () => {
  assert.equal(policy(15,[2,4,3,3,1]),0)
  assert.equal(policy(15,[2,4,3,3,1],{13:1<<21}),2)
  assert.equal(policy(15,[2,4,3,3,1],{13:1<<21,16:1}),4)
  assert.equal(policy(16,[4],{13:1<<22,17:5}),0)
  assert.equal(policy(16,[5],{13:1<<22,17:5}),1)
})

test('the rematch exchange can give priority to single-card primes', () => {
  assert.equal(policy(17,[2]),12)
  assert.equal(policy(17,[2],{13:1<<23}),2)
  assert.equal(policy(17,[2],{13:1<<23,18:3}),18)
  assert.equal(policy(17,[14],{13:1<<23,18:3}),32)
})
