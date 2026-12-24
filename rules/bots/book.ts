// 配札を見る前に公式botの定型を作る。公式ビルドで一度だけ実行する。
import { repertoire } from "./repertoire"

@external("book", "add")
declare function add(name: string, level: i32, text: string): void

const symbols = "0A23456789TJQK"
function prime(n: i32): bool {
  if (n < 2) return false
  for (let i = 2; i * i <= n; i++) if (n % i == 0) return false
  return true
}

// 同じ札の並べ替えは、通常時に一番強い形から覚える。
// 参考にした練習順と、各段階への割り当ては docs/bot.md を参照。
const strongest = new Map<string, i32>()
function difficulty(text: string, n: i32, best: bool): i32 {
  const width = text.length
  if (width <= 2) {
    // 小さい数、TにA・3・7・9を付ける形、2枚出しの上位5つ。
    return n <= 139 || n >= 613 ? 1 : 2
  }
  let faces = 0, awkward = 0, distinct = true
  for (let i = 0; i < width; i++) {
    const c = text.charAt(i)
    if ("TJQK".includes(c)) faces++
    // 5も複数枚の末尾には置けない。
    if ("24568TQ".includes(c)) awkward++
    if (text.indexOf(c) < i) distinct = false
  }
  if (width == 3) {
    // 四つ子素数は末尾をまとめて覚える。次は偶数消費型、絵札の切り札、
    // 数札だけで作れて札の重複がない組、語呂で対にできる形。
    if (text.startsWith("82")) return 1
    if ((!faces && text.startsWith("A9")) || text == "AT3" || text == "AT9" || text == "9T3" || text == "9T9") return 2
    if (best && (awkward == 2 || n >= 20000 || (!faces && distinct))) return 2
    return best || !faces ? 3 : 4
  }
  // 4枚では数札だけの組、余りやすい札を3枚使う組、絵札だけの組を先に。
  if (best && ((!faces && distinct) || awkward == 3 || faces == 4)) return 3
  // 最大の素数は上級までに揃う。達人は残りの並べ替えを覚えない。
  return best || (!faces && distinct) || faces == 4 ? 4 : 0
}

function visit(text: string, n: i32, emit: bool): void {
  if (prime(n)) {
    const key = text.split("").sort().join("")
    if (emit) {
      const level = difficulty(text, n, strongest.get(key) == n)
      if (level) add("prime", level, text)
    } else if (!strongest.has(key) || strongest.get(key) < n) strongest.set(key, n)
  }
  if (text.length == 4) return
  for (let r = 13; r >= 1; r--)
    visit(text + symbols.charAt(r), n * (r >= 10 ? 100 : 10) + r, emit)
}

// 特殊役と式は素数大富豪と合成数大富豪で共用する。
function basic(level: i32, patterns: string): void {
  const words = patterns.split(" ")
  for (let i = 0; i < words.length; i++) {
    const text = words[i]
    add("basic", level, text)
    if (text.includes("=") || text == "X" || text == "57" || text == "A729")
      add("composite", level, text)
  }
}

function tactics(): void {
  basic(1, "X 57 A729 4=2^2 6=2*3 8=2^3 T=2*5 Q=2*2*3 QK")
  basic(1, "223 227 263 269 463 467 487 643 647 683 827 863")
  basic(2, "QTA QT7 QT9 88A 883 887 KTQJ")
  basic(2, "9=3^2 Q=2^2*3 A6=2^4 A4=2*7 25=5^2 57=3*A9 A729=7*K*A9 KKJ KJQJ")
  basic(3, "4=2^2 8=2*2*2 A4=2*7 A5=3*5 A6=2^4 A8=2*3^2 2A=3*7 25=5^2 27=3^3 32=2^5 35=5*7 49=7^2 64=2^6 8A=3^4 A28=2^7 256=2^8 5A2=2^9 32768=2^A5 2T=2*3*5*7")
  basic(4, "KK=A3*TA KKQ=2^4*29*283 KKKQ=2^4*3*273569 KKJQ=2^3*A64K89 KKJQ=2^3*A64A389 KKQT=2*3*5*A67*262A KKQK=3*379*J549 KKJK=29*452797 KQJK=683*A92J")
  basic(4, "KK=TA*K KQ=2^5*4A KJ=3*A9*23 KT=2*5*KA 5QJ=6A7*83")
  // 末尾の切り札を分けても使える形と、偶数をまとめて出せる定型。
  basic(3, "443KJQJ 263KJQJ 349KKJ 367KKJ 24683 86423 6644227 8855QQTT9")
  basic(4, "383KJQJ 587KJQJ 739KKJ 883KKJ")
  basic(5, "KKK=3*7*K^2*37 KJKQ=2^4*8A9457 KKKK=K*73*TA*K7")
  basic(5, "AA3KJQJ A37KJQJ A49KJQJ 293KJQJ 359KJQJ 4A9KJQJ 6A7KJQJ 953KJQJ 97AKJQJ")
  basic(5, "A27KKJ 757KKJ 823KKJ A39KTQJ 277KTQJ 283KTQJ 499KTQJ 547KTQJ 57AKTQJ 577KTQJ 6A3KTQJ 883KTQJ 997KTQJ")
  basic(4, "KKJ KQK KJQJ KJTK KTQJ KKQKJ KKQTJ KKJTJ KQKKJ KQKQJ KQKJK KQKTJ KQQKJ KKKKTJ KKKQQJ KKKTJK KKKTTJ KKQQQJ KKQQTJ KKQJJJ KKQTJJ KKKKQTJ KKKQQQJ KKKQQJJ KKKQQTK KKKQTJK KKKJQQJ KKKJJJJ KKKJTQJ KKKKQQTJ KKKKJJQJ KKKKJTJJ KKKQKQTJ KKKQKTTJ KKKQQTJK KKKQJTQJ KKKQTQTJ KKKKQJJQJ KKKKQTQTJ KKKKJQTJJ KKKKJTQTJ KKKKTJTQJ KKKKTTQQJ KKKQKJQJJ KKKQKTQTJ")

  // 合成数大富豪では、余りやすい絵札や8を使う短い式も覚える。
  add("composite", 1, "JJ=J*TA")
  add("composite", 1, "KK=K*TA")
  add("composite", 1, "T5=3*5*7")
  add("composite", 1, "Q5=5^3")
  add("composite", 1, "Q3=3*4A")
  add("composite", 1, "Q9=3*43")
  add("composite", 1, "64=2^6")
  add("composite", 1, "8A=3^4")
  add("composite", 1, "A6=2^4")
  add("composite", 1, "A8=2*3^2")
  add("composite", 1, "J8=2*59")
  add("composite", 1, "9K=J*83")
  add("composite", 2, "Q2=2*6A")
  add("composite", 2, "T6=2*53")
  add("composite", 2, "T24=2^T")
  add("composite", 2, "256=2^8")
  add("composite", 2, "243=3^5")
  add("composite", 2, "729=3^6")
  add("composite", 2, "625=5^4")
  add("composite", 2, "343=7^3")
  add("composite", 2, "2048=2^J")
  add("composite", 2, "4096=2^Q")
  add("composite", 2, "8A92=2^K")
  add("composite", 1, "9=3*3")
  add("composite", 1, "A2=2*2*3")
  add("composite", 2, "A2=2^2*3")
  add("composite", 2, "A8=2*3*3")
  add("composite", 2, "25=5*5")
  add("composite", 2, "49=7*7")
  add("composite", 2, "22=2*J")
  add("composite", 2, "26=2*K")
  add("composite", 2, "33=3*J")
  add("composite", 2, "39=3*K")
  add("composite", 3, "55=5*J")
  add("composite", 3, "65=5*K")
  add("composite", 3, "77=7*J")
  add("composite", 3, "9A=7*K")
}

// 同じ121でも A2A と QA がある。0はXで補う。
function spellings(n: i32): string[] {
  if (!n) return [""]
  const words = spellings(n / 10)
  for (let i = 0; i < words.length; i++) words[i] += symbols.charAt(n % 10)
  const face = n % 100
  if (face >= 10 && face <= 13) {
    const prefix = spellings(n / 100)
    for (let i = 0; i < prefix.length; i++) words.push(prefix[i] + symbols.charAt(face))
  }
  return words
}

function products(): void {
  const primes = new Array<i32>()
  for (let n = 2; n <= 997; n++) if (prime(n)) primes.push(n)
  const rows = new Map<string, i32>()
  for (let i = 0; primes[i] <= 131; i++) {
    const a = primes[i], first = spellings(a)
    for (let j = i; j < primes.length; j++) {
      const b = primes[j], second = spellings(b)
      if (b > 131 && a > 13) break
      const level = b <= 13 ? 1 : b <= 47 ? 2 : b <= 131 ? 3 : a <= 5 ? 4 : 5
      const pairs = spellings(a * b)
      for (let l = 0; l < pairs.length; l++)
        for (let p = 0; p < first.length; p++)
          for (let q = 0; q < second.length; q++) {
            const prefix = pairs[l] + "=" + first[p]
            rows.set(prefix + "*" + second[q], level)
            if (a == b) rows.set(prefix + "^2", level)
          }
      for (let k = j; primes[k] <= 31; k++) {
        const c = primes[k], third = spellings(c)
        const triples = spellings(a * b * c)
        for (let l = 0; l < triples.length; l++)
          for (let p = 0; p < first.length; p++)
            for (let q = 0; q < second.length; q++)
              for (let r = 0; r < third.length; r++) {
                const prefix = triples[l] + "=" + first[p]
                rows.set(prefix + "*" + second[q] + "*" + third[r], 3)
                if (a == b) rows.set(prefix + "^2*" + third[r], 3)
                if (b == c) rows.set(prefix + "*" + third[r] + "^2", 3)
              }
      }
    }
  }
  // 左辺が2枚の式は累乗も使う。例 QQ = 2^2 * 3 * TA
  for (let x = 1; x <= 13; x++) {
    for (let y = 1; y <= 13; y++) {
      let n = x * (y >= 10 ? 100 : 10) + y
      if (prime(n)) continue
      let terms = [""]
      for (let i = 0; n > 1 && i < primes.length; i++) {
        const p = primes[i]
        if (n % p) continue
        let exponent = 0
        while (n % p == 0) {
          n /= p
          exponent++
        }
        const bases = spellings(p)
        const power = exponent == 1 ? "" : "^" + symbols.charAt(exponent)
        const next = new Array<string>()
        for (let j = 0; j < terms.length; j++)
          for (let k = 0; k < bases.length; k++)
            next.push(terms[j] + (terms[j].length ? "*" : "") + bases[k] + power)
        terms = next
      }
      for (let j = 0; j < terms.length; j++) {
        const text = symbols.charAt(x) + symbols.charAt(y) + "=" + terms[j]
        const level = terms[j].length <= 4 ? 1 : terms[j].length <= 6 ? 2 : 3
        if (!rows.has(text) || rows.get(text) > level) rows.set(text, level)
      }
    }
  }
  const keys = rows.keys()
  for (let i = 0; i < keys.length; i++) add("products", rows.get(keys[i]), keys[i])
}

export function build(): void {
  tactics()
  visit("", 0, false)
  visit("", 0, true)
  repertoire()
  products()
}
