import { cardsOnly } from './mode'
import { get } from 'svelte/store'
import { prefs } from '../app'
import type { Active } from './api'
import { displayName, highlights, imageMove, played } from './highlights'
import { numeric } from './draft'

export function saveFile(blob: Blob, name: string) {
  const url = URL.createObjectURL(blob)
  const a = document.createElement('a')
  a.href = url
  a.download = name
  a.click()
  setTimeout(() => URL.revokeObjectURL(url), 5000)
}

export function saveScore(room: Active) {
  saveFile(
    new Blob([room.score + '\n'], { type: 'text/plain;charset=utf-8' }),
    'qk-' + room.id + '.txt',
  )
}

// A result image uses only the finished game's public ranking and an accepted
// play. Session data, invitation URLs, chat and the remaining hands stay out.
export async function renderImage(room: Active, anonymous: boolean, index?: number) {
  const canvas = document.createElement('canvas')
  canvas.width = 1200
  canvas.height = 630
  const ctx = canvas.getContext('2d')
  if (!ctx) throw new Error('画像を作成できません。別のブラウザでお試しください。')
  await document.fonts.ready
  const options = get(prefs)
  const style = getComputedStyle(document.documentElement)
  const color = (name: string) => style.getPropertyValue('--' + name)
  const font = getComputedStyle(document.body).fontFamily
  const text = (s: string, x: number, y: number, size: number, ink = 'text', width = 1080) => {
    ctx.font = '700 ' + size + 'px ' + font
    ctx.fillStyle = color(ink)
    ctx.fillText(s, x, y, width)
  }
  const spotlight =
    index === undefined
      ? highlights(room).find((item) => !item.move.penalty)
      : imageMove(room, index, anonymous)
  ctx.fillStyle = color('bg')
  ctx.fillRect(0, 0, 1200, 630)
  ctx.fillStyle = color('accent-fill')
  ctx.fillRect(0, 0, 1200, 128)
  text('QK++', 48, 88, 64, 'on-accent')
  text(room.label + (room.official ? '' : '（改変あり）'), 304, 80, 40, 'on-accent', 848)
  const format = room.practice
    ? '指し直し'
    : room.tournament
      ? '大会'
      : room.config.ranked
        ? 'レート戦'
        : ''
  const base =
    !cardsOnly(room.config.settings) && room.config.settings.base !== 10
      ? room.config.settings.base + '進数'
      : ''
  text(
    [
      '第' + room.round + '局',
      room.players.length + '人戦',
      room.view.log.length + '手',
      format,
      base,
    ]
      .filter(Boolean)
      .join('　'),
    48,
    200,
    32,
    'muted',
  )
  const team = room.view.team
  for (const [i, seat] of room.view.rank.slice(0, 4).entries()) {
    const player = room.players[seat]
    const winner = team ? i < 2 : i === 0
    const duel = room.players.length === 2
    const y = duel ? 312 + i * 168 : 296 + i * 72
    const place = (team ? Math.floor(i / 2) : i) + 1 + '位'
    const side = team ? '　' + (seat % 2 ? 'B' : 'A') + '組' : ''
    text(place + side, 48, y, team || !winner ? 32 : 48, winner ? 'accent' : 'muted')
    const x = team ? 224 : 160
    const name = displayName(player, seat, anonymous)
    text(name, x, y, !team && winner ? 56 : 40, 'text', (spotlight ? 608 : 1152) - x)
    if (duel) {
      const moves = room.view.log.slice(room.practiceFrom || 0).filter((m) => m.seat === seat)
      const plays = moves.filter((m) => !m.penalty && m.action.type === 'play').length
      const passes = moves.filter((m) => m.action.type === 'pass').length
      const remaining = room.view.hands[seat].length
      text(
        '出した回数 ' + plays + '回　パス ' + passes + '回　残り ' + remaining + '枚',
        48,
        y + 56,
        28,
        'muted',
        560,
      )
    }
  }
  if (room.players.length > 4)
    text('ほか' + (room.players.length - 4) + '人', 160, 576, 28, 'muted')

  if (spotlight) {
    const s = room.config.settings
    const symbols = cardsOnly(s)
    const { move, index, label } = spotlight
    const line = played(move.action, symbols, s.base)
    ctx.fillStyle = color('surface')
    ctx.beginPath()
    ctx.roundRect(640, 232, 512, 352, 16)
    ctx.fill()
    text(label, 672, 292, 32, 'accent', 304)
    ctx.textAlign = 'right'
    text(index + 1 + '手目', 1120, 292, 28, 'muted', 128)
    ctx.textAlign = 'left'

    // Preserve the same order and notation as on the table. A very long
    // line shows its beginning followed by an explicit ellipsis.
    const shown = line.tokens.length <= 8 ? line.tokens : line.tokens.slice(0, 6)
    const abbreviated = line.tokens.length > shown.length
    const count = shown.filter(numeric).length
    const spacing = (shown.length - 1) * 8 + (shown.length - count) * 24 + (abbreviated ? 40 : 0)
    const width = Math.min(96, (448 - spacing) / Math.max(1, count))
    const height = (width * 88) / 63
    let x = 896 - (width * count + spacing) / 2
    for (const token of shown) {
      if (!numeric(token)) {
        const symbol = token === '*' ? '×' : token === '^' ? '指数' : '='
        ctx.textAlign = 'center'
        text(symbol, x + 12, 416, 28, 'text', 24)
        ctx.textAlign = 'left'
        x += 32
        continue
      }
      const [rank, suit] = line.cards[token]
      const digit: Record<string, string> = { A: '1', T: '10', J: '11', Q: '12', K: '13' }
      const face = options.notation === 'numbers' ? (digit[rank] ?? rank) : rank
      const symbol: Record<string, string> = { s: '♠', h: '♥', d: '♦', c: '♣' }
      const ink =
        suit === 'd' && options.fourColor
          ? 'blue'
          : suit === 'c' && options.fourColor
            ? 'green'
            : suit === 'h' || suit === 'd'
              ? 'red'
              : 'black'
      const y = 404 - height / 2
      ctx.beginPath()
      ctx.roundRect(x, y, width, height, width / 8)
      ctx.fillStyle = '#fff'
      ctx.fill()
      ctx.lineWidth = 3
      ctx.strokeStyle = color('line')
      ctx.stroke()
      if (symbol[suit]) text(symbol[suit], x + width / 12, y + width / 3, width * 0.32, ink)
      ctx.textAlign = 'center'
      text(face, x + width / 2, 404 + width / 5, width * 0.56, ink)
      ctx.textAlign = 'left'
      x += width + 8
    }
    if (abbreviated) text('…', x, 416, 32)
    if (symbols || line.text === 'X') {
      text(displayName(room.players[move.seat], move.seat, anonymous), 672, 540, 40, 'text', 448)
    } else {
      const pieces = line.text.split(/([=*^])/)
      let depth = 0
      const chunks = pieces.map((s) => {
        if (s === '^') depth++
        if (s === '=' || s === '*') depth = 0
        const value = s === '=' ? ' = ' : s === '*' ? ' × ' : s === '^' ? '' : s
        const size = depth ? 28 : 48
        ctx.font = '700 ' + size + 'px ' + font
        return { value, size, width: ctx.measureText(value).width, depth }
      })
      const total = chunks.reduce((n, c) => n + c.width, 0)
      if (total > 896) {
        text(spotlight.count + '枚出し', 672, 540, 40)
      } else {
        const scale = Math.min(1, 448 / Math.max(total, 1))
        let left = 896 - (total * scale) / 2
        for (const chunk of chunks) {
          text(chunk.value, left, 540 - chunk.depth * 20 * scale, chunk.size * scale)
          left += chunk.width * scale
        }
      }
    }
  }
  const png = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, 'image/png'))
  if (!png) throw new Error('画像を保存できません。ブラウザの保存設定を確認してください。')
  const id = anonymous || room.config.access !== 'public' ? 'result' : room.id
  return new File([png], 'qk-' + id + '.png', { type: 'image/png' })
}

export async function saveImage(room: Active, anonymous: boolean) {
  const file = await renderImage(room, anonymous)
  saveFile(file, file.name)
}
