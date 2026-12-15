// Browser-generated single-page A4 PDF. Rasterize the Japanese text locally
// so the recipient does not need the site's webfonts installed.
export async function certificate(
  title: string,
  recipient: string,
  honor: string,
  caption: string,
  date: string,
) {
  await document.fonts.ready
  const canvas = document.createElement('canvas')
  canvas.width = 1754
  canvas.height = 2480
  const ctx = canvas.getContext('2d')!
  ctx.fillStyle = '#ffffff'
  ctx.fillRect(0, 0, canvas.width, canvas.height)
  ctx.strokeStyle = '#047d2a'
  for (const margin of [80, 104]) {
    ctx.lineWidth = margin === 80 ? 6 : 2
    ctx.strokeRect(margin, margin, canvas.width - margin * 2, canvas.height - margin * 2)
  }
  ctx.textAlign = 'center'
  const text = (s: string, y: number, size: number, bold = false, color = '#15231b') => {
    ctx.fillStyle = color
    ctx.font = (bold ? '700 ' : '400 ') + size + 'px "IBM Plex Sans","IBM Plex Sans JP",sans-serif'
    ctx.fillText(s, 877, y, 1400)
  }
  text('QK++', 340, 72, true, '#047d2a')
  text(title, 680, 148, true)
  text(caption, 880, 56)
  text(honor, 1230, 124, true, '#047d2a')
  text(recipient + '　殿', 1490, 84, true)
  text(
    title === '免状' ? '上記の段級位を認定します。' : '上記の成績を収めたことを表彰します。',
    1700,
    52,
  )
  text(date, 2020, 48)
  text('素数大富豪  QK++', 2160, 56, true)
  const jpeg = await new Promise<Blob>((resolve, reject) =>
    canvas.toBlob(
      (b) => (b ? resolve(b) : reject(new Error('画像を生成できません。もう一度お試しください。'))),
      'image/jpeg',
      0.96,
    ),
  )
  const parts: BlobPart[] = []
  const offsets = [0]
  let size = 0
  function append(s: string) {
    parts.push(s)
    size += s.length
  }
  function obj(content: string) {
    offsets.push(size)
    append(offsets.length - 1 + ' 0 obj\n' + content + '\nendobj\n')
  }
  append('%PDF-1.4\n')
  obj('<< /Type /Catalog /Pages 2 0 R >>')
  obj('<< /Type /Pages /Count 1 /Kids [3 0 R] >>')
  obj(
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R /Resources << /XObject << /Image 5 0 R >> >> >>',
  )
  const draw = 'q 595 0 0 842 0 0 cm /Image Do Q\n'
  obj('<< /Length ' + draw.length + ' >>\nstream\n' + draw + 'endstream')
  offsets.push(size)
  append(
    '5 0 obj\n<< /Type /XObject /Subtype /Image /Width 1754 /Height 2480 /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length ' +
      jpeg.size +
      ' >>\nstream\n',
  )
  parts.push(jpeg)
  size += jpeg.size
  append('\nendstream\nendobj\n')
  const xref = size
  append('xref\n0 6\n0000000000 65535 f \n')
  for (const offset of offsets.slice(1)) append(String(offset).padStart(10, '0') + ' 00000 n \n')
  append('trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n' + xref + '\n%%EOF\n')
  const url = URL.createObjectURL(new Blob(parts, { type: 'application/pdf' }))
  const link = document.createElement('a')
  link.href = url
  link.download = 'QK++_' + title + '.pdf'
  link.click()
  window.setTimeout(() => URL.revokeObjectURL(url), 30000)
}
