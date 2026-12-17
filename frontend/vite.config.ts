import { defineConfig } from 'vite'
import { svelte } from '@sveltejs/vite-plugin-svelte'

const proxy = { '/api': { target: process.env.QK_BACKEND || 'http://127.0.0.1:34157', ws: true } }
export default defineConfig({
  plugins: [svelte()],
  worker: { format: 'es' },
  // Prebundle the on-demand compiler to keep Vite from reloading the
  // rules editor (and dropping the current source) on its first build.
  optimizeDeps: { include: ['assemblyscript/asc'] },
  server: { proxy, fs: { allow: ['.', '../rules/presets', '../rules/bots'] } },
  preview: { proxy },
  build: { target: 'es2022' },
})
