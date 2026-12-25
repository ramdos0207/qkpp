import { defineConfig } from 'vite'
import { svelte } from '@sveltejs/vite-plugin-svelte'
import { licenses } from './scripts/licenses.ts'

const proxy = { '/api': { target: process.env.QK_BACKEND || 'http://127.0.0.1:34157', ws: true } }
// Match deploy/nginx.conf. Vite injects style elements during development.
const headers = (dev: boolean) => ({
  'X-Frame-Options': 'DENY',
  'Content-Security-Policy': [
    "default-src 'self'",
    "base-uri 'none'",
    "object-src 'none'",
    "frame-ancestors 'none'",
    "frame-src 'none'",
    "form-action 'self'",
    "script-src 'self' 'wasm-unsafe-eval'",
    dev ? "style-src 'self' 'unsafe-inline'" : "style-src-attr 'unsafe-inline'",
    "img-src 'self' data: blob:",
    "connect-src 'self'",
  ].join('; '),
})

export default defineConfig({
  plugins: [svelte(), licenses()],
  worker: { format: 'es' },
  server: {
    proxy,
    headers: headers(true),
    fs: { allow: ['.', '../rules/presets', '../rules/bots'] },
  },
  preview: { proxy, headers: headers(false) },
  build: { target: 'es2022' },
})
