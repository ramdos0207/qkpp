// One job per process. Only the trusted SDK and compiler are loaded from disk.
import { readFileSync } from 'node:fs'
import { compile } from './compile.js'
import { compileBot } from './compile-bot.js'

const read = (file) => readFileSync(new URL(file, import.meta.url), 'utf8')
const botSdk = read('../bots/sdk.ts')
const sdk = read('../../frontend/src/rules/events/sdk.as')
const project = JSON.parse(readFileSync(0, 'utf8'))
try {
  const result = Object.hasOwn(project, 'bot')
    ? { bot: await compileBot(project.bot, botSdk) }
    : { rules: await compile(project.toml, project.sources, sdk, botSdk) }
  process.stdout.write(JSON.stringify(result))
} catch (error) {
  process.stdout.write(JSON.stringify({ error: String(error.message).slice(0, 3000) }))
}
