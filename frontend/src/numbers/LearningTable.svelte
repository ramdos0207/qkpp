<script lang="ts">
  import Surface from '../play/Surface.svelte'
  import Hand from '../play/Hand.svelte'
  import type { Exercise } from '../play/local'
  import type { Active, Send } from '../play/api'
  import type { Action } from '../rules/types'
  export let room: Active
  export let exercise: Exercise
  export let act: (action: Action) => void | Promise<void>
  export let busy: boolean
  export let done = false
  export let stopwatch = ''
  export let hint = ''
  export let subtitle = ''
  export let quiz: { title: string; cards: string[]; text: string } | undefined = undefined
  export let initialAction: Action | undefined = undefined
  const send: Send = async (op, data) => {
    const { index, action } = data as { index: number; action: Action }
    if (op !== 'action' || busy || done || index !== room.view.log.length) return false
    if ((action.type === 'pass' && !exercise.pass) || (action.type === 'draw' && !exercise.draw))
      return false
    await act(action)
    return true
  }
</script>

<Surface
  {room}
  {send}
  busy={busy || done}
  {stopwatch}
  {hint}
  {subtitle}
  {quiz}
  hideDeck={!exercise.draw || (done && !!quiz)}
>
  <slot name="above" />
  {#if !done}
    {#key initialAction}
      <Hand {room} {busy} {send} {exercise} {initialAction} />
    {/key}
  {/if}
  <slot />
  <svelte:fragment slot="side"><slot name="side" /></svelte:fragment>
</Surface>
