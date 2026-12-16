<script lang="ts">
  import { onMount } from 'svelte'
  import { cached, online, prefs, remember, sound } from '../app'
  import { timeToWarn, vibrate } from './alerts'
  import type { Room } from './api'
  export let room: Room
  export let syncing: boolean
  export let overlay: boolean
  export let clockOffset: number
  let warned = 0,
    now = Date.now()
  $: me = room.me
  onMount(() => {
    const timer = window.setInterval(() => (now = Date.now()), 200)
    return () => clearInterval(timer)
  })
  $: deadline = room.timer?.deadline
  $: if (
    $online &&
    !syncing &&
    room.phase === 'playing' &&
    me != null &&
    me === (room.eventView?.turn ?? room.view?.turn) &&
    !room.paused &&
    !overlay &&
    timeToWarn(deadline, now + clockOffset, $prefs.countdown, warned)
  )
    warn(deadline)

  function warn(until: number) {
    warned = until
    // Drawing a card, reloading the tab and reconnecting must not repeat a
    // warning for the same turn. Retain only recent warning keys.
    const key = room.id + '.' + me
    const recent = cached<Record<string, number>>('turnWarnings', {})
    if (recent[key] === until) return
    const entries = Object.entries(recent)
      .filter(([name]) => name !== key)
      .slice(-31)
    remember('turnWarnings', { ...Object.fromEntries(entries), [key]: until })
    sound('clock')
    vibrate($prefs)
  }
</script>
