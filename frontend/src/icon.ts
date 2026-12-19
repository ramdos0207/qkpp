const size = 128
export const iconTypes = ['image/png', 'image/jpeg', 'image/webp']

export async function prepareIcon(file: File) {
  if (!iconTypes.includes(file.type)) {
    throw new Error('この形式は使えません。PNG・JPEG・WebPの画像を選んでください。')
  }
  if (file.size > 5 * 1024 * 1024) {
    throw new Error('画像が大きすぎます。5MB以内の画像を選んでください。')
  }
  const image = await createImageBitmap(file).catch(() => {
    throw new Error('画像を読み込めませんでした。別の画像を選んでください。')
  })
  try {
    const canvas = document.createElement('canvas')
    canvas.width = canvas.height = size
    const ctx = canvas.getContext('2d')
    if (!ctx) throw new Error('画像を処理できません。ページを再読み込みしてください。')
    const { width, height } = image
    const side = Math.min(width, height)
    ctx.imageSmoothingQuality = 'high'
    ctx.drawImage(image, (width - side) / 2, (height - side) / 2, side, side, 0, 0, size, size)
    // Only the square pixels are sent. The preview stays local until the profile is saved.
    const pixels = ctx.getImageData(0, 0, size, size).data
    let binary = ''
    for (const byte of pixels) binary += String.fromCharCode(byte)
    return { preview: canvas.toDataURL(), rgba: btoa(binary) }
  } finally {
    image.close()
  }
}
