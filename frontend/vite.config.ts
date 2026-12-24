import { defineConfig } from 'vite'
import { svelte } from '@sveltejs/vite-plugin-svelte'
import { licenses } from './scripts/licenses.ts'

const proxy = { '/api': { target: process.env.QK_BACKEND || 'http://127.0.0.1:34157', ws: true } }
export default defineConfig({
  plugins: [svelte(), licenses()],
  worker: { format: 'es' },
  server: { proxy, fs: { allow: ['.', '../rules/presets', '../rules/bots'] } },
  preview: { proxy },
  build: { target: 'es2022' },
})
