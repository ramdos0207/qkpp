import { compileString } from "assemblyscript/asc";

// Only run the repository's offline generator here. A bot turn never has a
// primality oracle. Keep insertion order for tied scores and product recipes.
export async function buildBooks(source) {
  const { binary, stderr } = await compileString({
    "book.ts": source("book"),
    "repertoire.ts": source("repertoire"),
  }, { runtime: "stub" });
  if (!binary) throw Error(stderr.toString());
  const books = { basic: [], composite: [], prime: [], products: [] };
  function read(ptr) {
    const bytes = Buffer.from(instance.exports.memory.buffer);
    return bytes.toString("utf16le", ptr, ptr + bytes.readUInt32LE(ptr - 4));
  }
  const { instance } = await WebAssembly.instantiate(binary, {
    env: { abort() { throw Error("ブックを生成できません。"); } },
    book: {
      add(name, level, patterns) {
        const rows = books[read(name)];
        for (const pattern of read(patterns).split(" ")) rows.push([level, pattern]);
      },
    },
  });
  instance.exports.build();
  for (const name of ["basic", "composite"]) books[name].sort(([a], [b]) => a - b);
  const flat = (text) => BigInt([...text].map((s) => "0A23456789TJQK".indexOf(s)).join(""));
  books.prime.sort(([a, x], [b, y]) => a - b || x.length - y.length || Number(flat(x) - flat(y)));
  return books;
}
