import type { Position } from '../play/api'
import type { MoveRecord } from '../rules/types'
import type { Score, Step } from './sheet'
import type { PositionLab } from './position-lab'

export type Recreated = {
  position: Position
  log: MoveRecord[]
  remaining: number[]
  stopped: string
}

export function mismatch(step: Step, actual: MoveRecord) {
  if (step.value !== actual.value) return '数が一致しません。Xの宣言を確認してください。'
  if (step.penalty !== actual.penalty)
    return actual.penalty
      ? 'この宣言にはペナルティが必要です。ルールと,P(札)の記録を確認してください。'
      : 'この宣言は受理されます。ルールと,P(札)の記録を確認してください。'
  if (step.drawn.join('') !== actual.drawn.join(''))
    return (
      '引いた札が異なります。数譜は' +
      (step.drawn.join('') || 'なし') +
      '、再現時は' +
      (actual.drawn.join('') || 'なし') +
      'です。山札とルールを確認してください。'
    )
  if (step.out !== actual.out)
    return actual.out
      ? '手札がなくなりました。配札か、上がりの#が抜けていないか確認してください。'
      : '上がりの記録がありますが、手札が残ります。配札を確認してください。'
  return ''
}

// Only pass a matching prefix to the editor. The recorded side effects
// (including penalty cards and #) are claims, never commands to the engine.
export async function recreate(
  lab: PositionLab,
  position: Position,
  score: Score,
  progress: (n: number) => void,
): Promise<Recreated> {
  const { checked, stopped, counts } = await lab.compare(position, score.steps.slice(0, 512), {
    recordedEvents: true,
    progress,
  })
  for (const [i, actual] of checked.entries()) {
    const reason = mismatch(score.steps[i], actual)
    if (reason) return { position, log: checked.slice(0, i), remaining: counts[i], stopped: reason }
  }
  const limit =
    checked.length < score.steps.length ? '再現できるのはドローを含めて512手までです。' : ''
  return { position, log: checked, remaining: counts[checked.length], stopped: stopped || limit }
}
