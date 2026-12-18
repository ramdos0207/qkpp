import { TrialSession } from '../trial-session'
import type { Project } from './types'

type Build = {
  bundle: {
    preset: { rules: { id: string }[]; bot?: { source: string } }
    wasm: string
    botWasm?: string
  }
  reference?: string
}

export class EventTrial extends TrialSession {
  private cancelBuild?: () => void

  override close() {
    this.cancelBuild?.()
    super.close()
  }

  async build(project: Project, referenceSource?: string) {
    const compiler = new Worker(new URL('./events.worker.ts', import.meta.url), { type: 'module' })
    let timer = 0
    try {
      return await new Promise<Build>((resolve, reject) => {
        this.cancelBuild = () => reject(Error('ビルドを中止しました。'))
        timer = window.setTimeout(
          () => reject(Error('ビルド時間を超えました。ルールを確認してください。')),
          20000,
        )
        compiler.onerror = () =>
          reject(Error('コンパイラを起動できません。再読み込みしてください。'))
        compiler.onmessage = ({ data }) =>
          data.error ? reject(Error(data.error)) : resolve(data.result)
        compiler.postMessage({ project, referenceSource })
      })
    } finally {
      clearTimeout(timer)
      compiler.terminate()
      this.cancelBuild = undefined
    }
  }

  async start<T>(project: Project, referenceSource: string | undefined, options: object) {
    const { bundle, reference } = await this.build(project, referenceSource)
    const opening = await this.ask<T>('events.start', { bundle, ...options })
    // Keep the optional opponent out of the frame carrying the rules and main strategy.
    if (reference !== undefined) {
      try {
        await this.ask('events.reference', { wasm: reference })
      } catch (e) {
        if (this.lost) throw e
        throw Error('比較用botの戦略を確認してください。\n' + (e as Error).message)
      }
    }
    return opening
  }
}
