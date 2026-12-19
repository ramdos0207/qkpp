export function replayPath(id: string, index: number, hidden = false, key = '') {
  return '/replay/' + id + '/' + index + (hidden ? '/hand' : '') + (key ? '/' + key : '')
}

export function positionLabel(index: number, total: number) {
  return index === total ? '終局' : index === 0 ? '配札直後' : index + 1 + '手目の前'
}
