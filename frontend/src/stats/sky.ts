import { exactPosition, position, numeric, ulam, type Entry } from './model'

export type Point = { x: number; y: number }
type StarEntry = Pick<
  Entry,
  'number' | 'prime' | 'first' | 'firstKind' | 'count' | 'hnp' | 'discovery'
>
export type Star = Point & { n: string; entry?: StarEntry }
export type View = Point & { scale: number }
export const initialView: View = { x: 0, y: 0, scale: 20 }
export const maxScale = 96
export const fullSkySide = 501
let background: Star[] | undefined

export function knownStars(entries: StarEntry[]) {
  return new Map(
    entries.filter((e) => e.number !== '0' && e.number !== '1').map((e) => [e.number, e]),
  )
}

// Build the field only when the book, filter or origin changes. The uncollected
// primes are bounded, while encounters can lie on arbitrarily distant rings.
export function skyField(known: Map<string, StarEntry>, filter: string, origin: string) {
  const [cx, cy] = exactPosition(origin)
  const stars: Star[] = []
  if (filter === 'all' || filter === 'primes') {
    background ??= ulam(fullSkySide)
    const dx = (fullSkySide - 1) / 2 + Number(cx)
    const dy = (fullSkySide - 1) / 2 + Number(cy)
    for (const { n, x, y } of background) {
      if (!known.has(n)) stars.push({ n, x: x - dx, y: y - dy })
    }
  }
  for (const [n, entry] of known) {
    if (filter === 'hnp' && !entry.hnp) continue
    if (filter === 'primes' && !entry.prime) continue
    if (filter === 'composites' && entry.prime) continue
    // Subtract before conversion to preserve adjacent 512-digit numbers.
    if (origin === '1' && n.length < 15) {
      const [x, y] = position(Number(n))
      stars.push({ n, entry, x, y })
    } else {
      const [x, y] = exactPosition(n)
      stars.push({ n, entry, x: Number(x - cx), y: Number(y - cy) })
    }
  }
  return stars.sort((a, b) => numeric(a.n, b.n))
}

export function visibleStars(field: Star[], view: View, width: number, height: number) {
  const stars: Star[] = []
  for (const star of field) {
    const x = width / 2 + (star.x - view.x) * view.scale
    const y = height / 2 + (star.y - view.y) * view.scale
    if (x >= 0 && x < width && y >= 0 && y < height) stars.push({ ...star, x, y })
  }
  return stars
}

// Move the world point under 'from' to 'to'. Both are relative to the
// viewport centre, so the same transform handles dragging, zoom and pinch.
export function transform(view: View, from: Point, to: Point, scale: number): View {
  return {
    x: view.x + from.x / view.scale - to.x / scale,
    y: view.y + from.y / view.scale - to.y / scale,
    scale,
  }
}

export function nearest(stars: Star[], point: Point, distance: number) {
  let closest: Star | undefined
  for (const star of stars) {
    const d = Math.hypot(star.x - point.x, star.y - point.y)
    if (d < distance) {
      closest = star
      distance = d
    }
  }
  return closest
}

export function drawSky(canvas: HTMLCanvasElement, stars: Star[], scale: number) {
  const ctx = canvas.getContext('2d')
  if (!ctx) return
  const ratio = Math.min(3, window.devicePixelRatio || 1)
  const width = Math.round(canvas.clientWidth * ratio)
  const height = Math.round(canvas.clientHeight * ratio)
  if (canvas.width !== width) canvas.width = width
  if (canvas.height !== height) canvas.height = height
  ctx.setTransform(ratio, 0, 0, ratio, 0, 0)
  ctx.clearRect(0, 0, canvas.clientWidth, canvas.clientHeight)
  const style = getComputedStyle(canvas)
  const color = (name: string) => style.getPropertyValue('--sky-' + name)
  const unlit = color('unlit')
  const met = color('met')
  const hnp = color('hnp')
  const discovery = color('discovery')
  const composite = color('composite')
  const fontSize = parseFloat(style.fontSize)
  ctx.font = style.fontWeight + ' ' + style.fontSize + ' ' + style.fontFamily
  ctx.textAlign = 'center'
  const small = Math.max(0.65, Math.min(4, scale * 0.13))
  const large = Math.max(2.5, Math.min(7, scale * 0.3))
  // Draw encounters last so they stay visible when zoomed all the way out.
  for (const lit of [false, true]) {
    for (const { n, x, y, entry } of stars) {
      if (!!entry !== lit) continue
      if (entry && !entry.prime) {
        ctx.lineWidth = 2
        ctx.strokeStyle = composite
        ctx.strokeRect(x - large, y - large, 2 * large, 2 * large)
      } else {
        ctx.fillStyle = entry?.discovery ? discovery : entry?.hnp ? hnp : entry ? met : unlit
        ctx.beginPath()
        ctx.arc(x, y, lit ? large : small, 0, Math.PI * 2)
        ctx.fill()
      }
      if (scale >= fontSize * 3 && ctx.measureText(n).width + 4 < scale) {
        ctx.fillStyle = met
        ctx.fillText(n, x, y + large + fontSize + 4)
      }
    }
  }
}
