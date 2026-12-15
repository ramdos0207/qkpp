import type { Active } from './api'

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

// Create a local image, without session data, timestamps, URLs, or chat.
export async function saveImage(room: Active) {
  const canvas = document.createElement('canvas')
  canvas.width = 1200
  canvas.height = 630
  const ctx = canvas.getContext('2d')
  if (!ctx) throw new Error('画像を作成できません。別のブラウザでお試しください。')
  await document.fonts.ready
  const style = getComputedStyle(document.documentElement)
  const color = (name: string) => style.getPropertyValue('--' + name)
  const font = getComputedStyle(document.body).fontFamily
  const text = (s: string, x: number, y: number, size: number, ink = 'text', width = 1080) => {
    ctx.font = '700 ' + size + 'px ' + font
    ctx.fillStyle = color(ink)
    ctx.fillText(s, x, y, width)
  }
  ctx.fillStyle = color('bg')
  ctx.fillRect(0, 0, 1200, 630)
  ctx.fillStyle = color('accent-fill')
  ctx.fillRect(0, 0, 1200, 128)
  text('QK++', 56, 86, 64, 'on-accent')
  text(room.label + (room.official ? '' : '（改変あり）'), 320, 82, 40, 'on-accent', 820)
  text(
    '第' + room.round + '局　' + room.players.length + '人戦　' + room.view.log.length + '手',
    56,
    200,
    32,
    'muted',
  )
  if (room.view.team) {
    for (const [i, seat] of room.view.rank.entries()) {
      const y = 288 + i * 84
      text(
        (i < 2 ? '1位' : '2位') + '　' + (seat % 2 ? 'B' : 'A') + '組',
        56,
        y,
        32,
        i < 2 ? 'accent' : 'muted',
      )
      text(room.players[seat].name, 320, y, 44, 'text', 820)
    }
  } else {
    const winner = room.players[room.view.rank[0]]
    text('1位', 56, 308, 48, 'accent')
    text(winner.name, 200, 308, 64, 'text', 940)
    for (const [i, seat] of room.view.rank.slice(1, 4).entries()) {
      text(i + 2 + '位', 56, 386 + 64 * i, 32, 'muted')
      text(room.players[seat].name, 200, 386 + 64 * i, 40, 'text', 940)
    }
    if (room.players.length > 4)
      text('ほか' + (room.players.length - 4) + '人', 200, 580, 32, 'muted')
  }
  const png = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, 'image/png'))
  if (!png) throw new Error('画像を保存できません。ブラウザの保存設定を確認してください。')
  saveFile(png, 'qk-' + room.id + '.png')
}
