// Names that become TOML keys or source file names must also be safe JS object keys.
export function identifierError(value: string, label: string) {
  if (value in Object.prototype) return 'この' + label + 'は予約されています。'
  if (!/^[A-Za-z_]\w{0,63}$/.test(value))
    return label + 'は英字か下線で始め、半角英数字と下線で64文字以内にしてください。'
  return ''
}

// The engine measures IDs and input names in UTF-8 bytes. They are not source identifiers.
export function controlError(value: string, label: string, field = false) {
  if (!value || new TextEncoder().encode(value).length > 64)
    return label + 'を1〜64バイトで入力してください。'
  if (field) {
    if (value in Object.prototype || value === 'prototype') return 'この入力名は予約されています。'
    if (value.includes('.')) return '入力名にピリオドは使えません。'
  } else if (value.startsWith('$')) return 'IDの先頭に $ は使えません。'
  return ''
}
