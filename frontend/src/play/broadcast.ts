// Keys are hexadecimal. A separate ~ segment is local to the display;
// neither the public nor keyed form sends those preferences to the server.
export function streamPath(
  id: string,
  key: string,
  anonymous: boolean,
  hideHands: boolean,
  recent: number,
) {
  const style = (anonymous ? 'n' : '') + (hideHands ? 'h' : '') + (recent || '')
  return '/overlay/' + id + (key ? '/' + key : '') + (style ? '/~' + style : '')
}

export function streamSettings([key = '', settings = '']: string[]) {
  const unkeyed = key.startsWith('~')
  const style = unkeyed ? key : settings
  const flags = style.startsWith('~') ? style.slice(1) : ''
  return {
    key: unkeyed ? '' : key,
    anonymous: flags.includes('n'),
    hideHands: flags.includes('h'),
    recent: flags.includes('5') ? 5 : flags.includes('3') ? 3 : 0,
  }
}
