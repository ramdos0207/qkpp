import { defineConfig, type Plugin } from 'vite'
import { svelte } from '@sveltejs/vite-plugin-svelte'
import { licenses } from './scripts/licenses.ts'
import { pageEnabled, parseFeatures } from './src/features.ts'
import manifest from './src/manifest.json' with { type: 'json' }

function webManifest(): Plugin {
  const fileName = 'manifest.webmanifest'
  let source: string
  return {
    name: 'qk-web-manifest',
    configResolved({ env }) {
      const features = parseFeatures(env.VITE_FEATURES)
      const shortcuts = manifest.shortcuts.filter((item) => pageEnabled(item.url, features))
      source = JSON.stringify({ ...manifest, shortcuts })
    },
    configureServer(server) {
      server.middlewares.use('/' + fileName, (_req, res) => {
        res.setHeader('Content-Type', 'application/manifest+json')
        res.end(source)
      })
    },
    generateBundle() {
      this.emitFile({ type: 'asset', fileName, source })
    },
  }
}

const proxy = { '/api': { target: process.env.QK_BACKEND || 'http://127.0.0.1:34157', ws: true } }
export default defineConfig({
  plugins: [svelte(), webManifest(), licenses()],
  worker: { format: 'es' },
  server: { proxy, fs: { allow: ['.', '../rules/presets', '../rules/bots'] } },
  preview: { proxy },
  build: { target: 'es2022', outDir: process.env.QK_TEST_BUILD ? '.vite/test' : 'dist' },
})
