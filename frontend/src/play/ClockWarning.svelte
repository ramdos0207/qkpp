<script lang="ts">
  import { onMount } from 'svelte'
  import { cached, online, prefs, remember, sound } from '../app'
  import { timeToWarn, vibrate } from './alerts'
  import type { Room } from './api'
  interface Props {
    room: Room
    syncing: boolean
    overlay: boolean
    clockOffset: number
  }

  let { room, syncing, overlay, clockOffset }: Props = $props()
  let warned = $state(0),
    now = $state(Date.now())
  onMount(() => {
    const timer = window.setInterval(() => (now = Date.now()), 200)
    return () => clearInterval(timer)
  })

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
  const me = $derived(room.me)
  const deadline = $derived(room.timer?.deadline)
  $effect(() => {
    if (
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
  })
</script>
