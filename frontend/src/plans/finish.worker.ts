import { finish, type FinishRequest } from './finish'

self.onmessage = ({ data }: MessageEvent<FinishRequest>) => {
  self.postMessage(finish(data))
}
