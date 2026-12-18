// Build the finite syllabus without consulting any player's hand.
import { readFileSync } from "node:fs";

const symbols = "0A23456789TJQK";
function prime(n) {
  if (n < 2) return false;
  for (let i = 2; i * i <= n; i++) if (n % i === 0) return false;
  return true;
}

function level(width, n) {
  if (n <= 99 || (width <= 2 && n <= 999)) return 1;
  if (width <= 2 || n <= 299) return 2;
  if (n <= 999) return n % 5 === 1 ? 3 : 2;
  if (width === 3) return n % 4 === 1 ? 3 : 4;
  if (n % 11 === 1) return 3;
  return n % 7 < 3 ? 4 : 5;
}

export function primeBook() {
  const rows = [];
  function visit(text, n) {
    if (prime(n)) rows.push([level(text.length, n), text]);
    if (text.length === 4) return;
    for (let r = 13; r >= 1; r--)
      visit(text + symbols[r], n * (r >= 10 ? 100 : 10) + r);
  }
  visit("", 0);
  const long = readFileSync(
    new URL("../../engine/src/advice/repertoire.txt", import.meta.url), "utf8",
  );
  for (const line of long.trim().split(/\r?\n/)) {
    const [difficulty, ...patterns] = line.trim().split(/\s+/);
    for (const pattern of patterns) rows.push([Number(difficulty), pattern]);
  }
  const flat = (text) => BigInt([...text].map((s) => symbols.indexOf(s)).join(""));
  rows.sort(([a, x], [b, y]) => a - b || x.length - y.length || Number(flat(x) - flat(y)));
  return rows;
}

// Special plays and familiar factorisations, shared with post-game review.
export const basicBook = [
  [1, "X 57 A729 4=2^2 6=2*3 8=2^3 T=2*5 Q=2*2*3 QK"],
  [2, "QTA QT7 QT9 88A 883 887"],
  [2, "9=3^2 Q=2^2*3 A6=2^4 A4=2*7 25=5^2 57=3*A9 A729=7*K*A9 KKJ KJQJ"],
  [3, "4=2^2 8=2*2*2 A4=2*7 A5=3*5 A6=2^4 A8=2*3^2 2A=3*7 25=5^2 27=3^3 32=2^5 35=5*7 49=7^2 64=2^6 8A=3^4 A28=2^7 256=2^8 5A2=2^9 32768=2^A5 2T=2*3*5*7"],
  [4, "KK=A3*TA KKQ=2^4*29*283 KKKQ=2^4*3*273569 KKJQ=2^3*A64K89 KKJQ=2^3*A64A389 KKQT=2*3*5*A67*262A KKQK=3*379*J549 KKJK=29*452797 KQJK=683*A92J"],
  [4, "KKJ KQK KJQJ KJTK KTQJ KKQKJ KKQTJ KKJTJ KQKKJ KQKQJ KQKJK KQKTJ KQQKJ KKKKTJ KKKQQJ KKKTJK KKKTTJ KKQQQJ KKQQTJ KKQJJJ KKQTJJ KKKKQTJ KKKQQQJ KKKQQJJ KKKQQTK KKKQTJK KKKJQQJ KKKJJJJ KKKJTQJ KKKKQQTJ KKKKJJQJ KKKKJTJJ KKKQKQTJ KKKQKTTJ KKKQQTJK KKKQJTQJ KKKQTQTJ KKKKQJJQJ KKKKQTQTJ KKKKJQTJJ KKKKJTQTJ KKKKTJTQJ KKKKTTQQJ KKKQKJQJJ KKKQKTQTJ"],
].flatMap(([level, list]) => list.split(" ").map((text) => [level, text]));

// Keep the same three special plays. Practise additional short equations
// without changing which plays the standard prime bot remembers.
export const compositeBook = [
  ...basicBook.filter(([, text]) =>
    text.includes("=") || ["X", "57", "A729"].includes(text),
  ),
  [1, "9=3*3"],
  [1, "A2=2*2*3"],
  [2, "A2=2^2*3"],
  [2, "A8=2*3*3"],
  [2, "25=5*5"],
  [2, "49=7*7"],
  [2, "22=2*J"],
  [2, "26=2*K"],
  [2, "33=3*J"],
  [2, "39=3*K"],
  [3, "55=5*J"],
  [3, "65=5*K"],
  [3, "77=7*J"],
  [3, "9A=7*K"],
].sort(([a], [b]) => a - b);

// One product can be written with ranks or face cards, e.g. 121 as A2A or QA.
// A literal 0 requires X. Enumerate spellings once, independently of the deal.
function spellings(n) {
  if (!n) return [""];
  const words = spellings(Math.floor(n / 10)).map((s) => s + symbols[n % 10]);
  const face = n % 100;
  if (face >= 10 && face <= 13)
    for (const s of spellings(Math.floor(n / 100))) words.push(s + symbols[face]);
  return words;
}

// Extra practice for the factors-only game. Keep the shared special plays
// and short equations available separately to other strategies.
export function productBook() {
  const primes = [];
  for (let n = 2; n <= 131; n++) if (prime(n)) primes.push(n);
  const rows = new Map();
  for (const a of primes) {
    for (const b of primes) {
      if (a > b) continue;
      const level = b <= 13 ? 1 : b <= 47 ? 2 : 3;
      for (const left of spellings(a * b))
        for (const p of spellings(a))
          for (const q of spellings(b)) {
            rows.set(left + "=" + p + "*" + q, level);
            if (a === b) rows.set(left + "=" + p + "^2", level);
          }
      for (const c of primes) {
        if (c > 31) break;
        if (c < b) continue;
        for (const left of spellings(a * b * c))
          for (const p of spellings(a))
            for (const q of spellings(b))
              for (const r of spellings(c)) {
                rows.set(left + "=" + p + "*" + q + "*" + r, 3);
                if (a === b) rows.set(left + "=" + p + "^2*" + r, 3);
                if (b === c) rows.set(left + "=" + p + "*" + r + "^2", 3);
              }
      }
    }
  }
  return Array.from(rows, ([text, level]) => [level, text]);
}
