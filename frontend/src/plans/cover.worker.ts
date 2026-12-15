import { group } from './cover'
self.onmessage = ({ data }) => {
  try {
    self.postMessage({ result: group(data.hand, data.plays, data.goal, data.reverse) })
  } catch (e) {
    self.postMessage({ error: (e as Error).message })
  }
}
