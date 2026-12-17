// Names that become TOML keys or source file names must also be safe JS object keys.
export function identifierError(value: string, label: string) {
  if (value in Object.prototype) return 'この' + label + 'は予約されています。'
  if (!/^[A-Za-z_]\w{0,63}$/.test(value))
    return label + 'は英字か下線で始め、半角英数字と下線で64文字以内にしてください。'
  return ''
}
