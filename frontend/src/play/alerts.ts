import { quietNow, type Preferences } from '../preferences'

export function vibrate(settings: Preferences) {
  if (!settings.vibrate || quietNow(settings) || !('vibrate' in navigator)) return
  try {
    navigator.vibrate(120)
  } catch {
    // A browser may expose vibration while blocking it for this document.
  }
}

export function timeToWarn(
  deadline: number | null | undefined,
  now: number,
  seconds: number,
  lastDeadline: number,
): deadline is number {
  return (
    !!deadline && deadline !== lastDeadline && deadline > now && deadline - now <= seconds * 1000
  )
}
