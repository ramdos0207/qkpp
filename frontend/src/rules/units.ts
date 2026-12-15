// Check only congruence modulo ten. The engine still checks the full product
// and the primality of every base. Read X values in declaration order.
export const unitsCheck = `function unitsMismatch(): bool {
  if (get(20,0) != 10 || !get(11,0) || get(14,0)) return false
  let x = 0, left = 0, right = 1
  for (let i = 0; i < get(0,0); i++) {
    let v = get(1,i)
    left = (v == 14 ? get(15,x++) : v) % 10
  }
  for (let i = 0; i < get(40,0); i++) {
    let unit = 0
    for (let j = 0; j < get(41,i); j++) {
      let v = get(43,(i << 16) | j)
      unit = (v == 14 ? get(15,x++) : v) % 10
    }
    let count = get(42,i), power = 0, positive = false
    for (let k = 0; k < count; k++) {
      let v = get(44,(i << 16) | k)
      if (v == 14) v = get(15,x++)
      positive = positive || v > 0
      power = (power * (v >= 10 ? 100 : 10) + v) % 4
    }
    // Positive powers have the same last digit every four steps.
    if (!count) power = 1
    else if (positive && power == 0) power = 4
    for (let t = 0; t < power; t++) right = (right * unit) % 10
  }
  return left != right
}`
