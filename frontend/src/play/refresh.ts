// Each revision means the current state might have changed. Keep at most one
// read in flight and one follow-up, even on connections with high latency. A
// caller awaiting a write can await the first read started after that write.
export function queueRefresh(fetch: () => Promise<void>) {
  let active = true
  let current = Promise.resolve()
  let pending: Promise<void> | undefined
  function load(_revision?: number) {
    if (!pending) {
      pending = current.then(() => {
        pending = undefined
        if (active) return fetch()
      })
      current = pending.catch(() => {})
    }
    return pending
  }
  return {
    load,
    stop: () => {
      active = false
    },
    get active() {
      return active
    },
  }
}
