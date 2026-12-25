<script lang="ts">
  import type { Snippet } from 'svelte'
  import Surface from '../play/Surface.svelte'
  import Hand from '../play/Hand.svelte'
  import type { Exercise } from '../play/local'
  import type { Active, Send } from '../play/api'
  import type { Action } from '../rules/types'
  interface Props {
    room: Active
    exercise: Exercise
    act: (action: Action) => void | Promise<void>
    busy: boolean
    done?: boolean
    singlePlayer?: boolean
    separatePiles?: boolean
    stopwatch?: string
    subtitle?: string
    quiz?: { title: string; cards: string[]; text: string }
    above?: Snippet
    children?: Snippet
    side?: Snippet
  }

  let {
    room,
    exercise,
    act,
    busy,
    done = false,
    singlePlayer = false,
    separatePiles = false,
    stopwatch = '',
    subtitle = '',
    quiz,
    above,
    children,
    side,
  }: Props = $props()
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
  {subtitle}
  {singlePlayer}
  {side}
  {quiz}
  hidePublicHands={separatePiles}
  hideDeck={!exercise.draw || (done && !!quiz) || (separatePiles && !room.view.remaining)}
>
  {@render above?.()}
  {#if !done}
    <Hand {room} {busy} {send} {exercise} />
  {/if}
  {@render children?.()}
</Surface>
