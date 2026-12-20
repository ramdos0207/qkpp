// Append a custom section with an ASCII name and a single version byte.
// Both lengths fit in one unsigned LEB128 byte for the two SDK names.
export function versionedWasm(bytes, name, version) {
  const section = Buffer.from([0, name.length + 2, name.length, ...Buffer.from(name), version])
  return Buffer.concat([bytes, section]).toString('base64')
}
