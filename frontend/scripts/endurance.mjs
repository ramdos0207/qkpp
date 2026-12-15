// Continuous real-time solo games against the five server bots. Run this only
// on a disposable local instance. Completed matches remain in its history.
import { strict as assert } from 'node:assert'
import { setTimeout as delay } from 'node:timers/promises'
import { create, log } from './local-client.mjs'

const rounds = Number(process.argv[2] || 1)
const clients = Number(process.argv[3] || 1)
assert(Number.isInteger(rounds) && rounds >= 1 && rounds <= 500)
assert(Number.isInteger(clients) && clients >= 1 && clients <= 5)

// A small, independent client. Try a prime with up to three cards, keep
// jokers for single-card plays and draw when stuck on an empty table.
function move({ hands: [hand], field, drew, remaining, revolution }) {
  const play = (cards) => ({ type: 'play', cards })
  const wild = hand.find((c) => c.startsWith('X'))
  const cards = hand.filter((c) => !c.startsWith('X')).slice(0, 18)
  const goal = Number(field?.value || 0)
  for (const size of field ? [field.cards.length] : [3, 2, 1]) {
    if (size > 3) break
    let best
    function search(prefix, left, digits) {
      if (prefix.length === size) {
        const n = Number(digits)
        if (field && !(revolution ? n < goal : n > goal)) return
        if (best && !(revolution ? n < best.n : n > best.n)) return
        if (n < 2) return
        for (let i = 2; i * i <= n; i++) if (n % i === 0) return
        best = { cards: prefix, n }
        return
      }
      for (const card of left) {
        const rest = left.slice()
        rest.splice(rest.indexOf(card), 1)
        search([...prefix, card], rest, digits + '_A23456789TJQK'.indexOf(card[0]))
      }
    }
    search([], cards, '')
    if (best) return play(best.cards)
    if (size === 1 && wild) return play([wild])
  }
  return { type: !field && !drew && remaining ? 'draw' : 'pass' }
}

async function run(worker) {
  const player = await create()
  let actions = 0
  let wins = 0
  const latency = []
  const start = Date.now()
  try {
    for (let round = 0; round < rounds; round++) {
      const level = ((round + worker) % 5) + 1
      const { id } = await player.request('play.solo', { level })
      const began = Date.now()
      let reconnect = true
      for (;;) {
        const state = await player.request('play.room', { id })
        const { view } = state
        if (view.finished) {
          assert.equal(view.rank.length, 2)
          assert(!view.hands.flat().includes('?'))
          wins += Number(view.rank[0] === 0)
          break
        }
        assert.equal(state.me, 0)
        assert(view.hands[1].every((c) => c === '?'))
        assert(!view.hands[0].includes('?'))
        assert(Date.now() - began < 600_000, 'game did not end within ten minutes')
        if (view.turn === 0) {
          if (reconnect && view.log.length > 1) {
            reconnect = false
            player.disconnect()
            const next = await player.request('play.room', { id })
            assert.deepEqual(next.view, view)
          }
          const action = move(view)
          const t = performance.now()
          await player.request('play.action', { id, index: view.log.length, action })
          latency.push(performance.now() - t)
          actions++
        }
        await delay(850)
      }
      const profile = await player.request('stats.profile')
      assert.equal(profile.games, round + 1)
      assert.equal(profile.wins, wins)
      assert.equal(profile.ratedGames, 0)
      if (round === 0 || (round + 1) % 10 === 0 || round + 1 === rounds) {
        const book = await player.request('stats.book')
        assert.equal(book.entries.filter((e) => e.hnp).length, profile.count)
        const history = await player.request('stats.history')
        assert.equal(history.length, round + 1)
        assert.equal(history[0].id, id)
        const ordered = latency.toSorted((a, b) => a - b)
        const p95 = Math.round(ordered[Math.floor(ordered.length * 0.95)])
        log(
          `Seat ${worker + 1}: ${round + 1}/${rounds} games, ${wins} wins, ${actions} actions, p95 ${p95} ms, ${profile.count} primes, ${Math.round((Date.now() - start) / 1000)} s`,
        )
      }
    }
  } finally {
    player.disconnect()
    await player.session('delete')
  }
}
const outcomes = await Promise.allSettled(Array.from({ length: clients }, (_, i) => run(i)))
for (const result of outcomes) if (result.status === 'rejected') throw result.reason
log('Complete.')
