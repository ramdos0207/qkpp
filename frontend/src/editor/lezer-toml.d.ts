// lezer-toml 1.0 ships index.d.ts but omits it from the package's exports.
declare module 'lezer-toml' {
  export const parser: import('@lezer/common').Parser
}
