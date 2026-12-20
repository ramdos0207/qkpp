import { mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { deepStrictEqual, ok } from "node:assert";
import { compile } from "./compiler/compile.js";
import { example, titles } from "../frontend/src/rules/events/catalog.js";

const dir = new URL("presets/", import.meta.url);
const files = {};
for (const folder of readdirSync(dir)) {
  for (const name of readdirSync(new URL(folder + "/", dir))) {
    if (/\.(ts|toml)$/.test(name))
      files["/" + folder + "/" + name] = readFileSync(
        new URL(folder + "/" + name, dir),
        "utf8",
      );
  }
}
const sdk = readFileSync(
  new URL("../frontend/src/rules/events/sdk.as", import.meta.url),
  "utf8",
);
const output = new URL("events.json", import.meta.url);
const botSource = (id) => readFileSync(new URL("bots/" + id + ".ts", import.meta.url), "utf8");
const botSdk = botSource("sdk");
const catalog = {};
for (const id of Object.keys(titles)) {
  const { toml, sources } = example(id, files);
  catalog[id] = await compile(toml, sources, sdk);
}
if (process.argv.includes("--check"))
  deepStrictEqual(
    readFileSync(output, "utf8"),
    JSON.stringify(catalog, null, 2) + "\n",
  );
else writeFileSync(output, JSON.stringify(catalog, null, 2) + "\n");

const { compileBot } = await import("./compiler/compile-bot.js");
const { buildBooks } = await import("./build-books.mjs");
const { strategySource } = await import("./bots/source.js");
const books = await buildBooks(botSource);
const bookFile = new URL("bots/patterns.json", import.meta.url);
const patterns = JSON.stringify(books) + "\n";
if (process.argv.includes("--check")) deepStrictEqual(readFileSync(bookFile, "utf8"), patterns);
else writeFileSync(bookFile, patterns);
const registry = JSON.parse(readFileSync(new URL("bots/catalog.json", import.meta.url), "utf8"));
const programs = {};
for (const name of new Set(Object.values(registry.strategies))) {
  const source = strategySource(name, (id) => botSource("strategies/" + id), books);
  const wasm = await compileBot(source, botSdk);
  ok(Buffer.byteLength(JSON.stringify({ bot: source })) <= 96 * 1024, name + " source");
  ok(wasm.length <= 128 * 1024, name + " Wasm");
  programs[name] = wasm;
}
const bots = {
  ...registry,
  programs,
  auto: await compileBot(botSource("auto"), botSdk),
};
const botFile = new URL("bots.json", import.meta.url);
const built = JSON.stringify(bots) + "\n";
if (process.argv.includes("--check"))
  deepStrictEqual(readFileSync(botFile, "utf8"), built);
else writeFileSync(botFile, built);

// The checked-in Wasm programs include the AssemblyScript runtime.
const notices = new URL("assemblyscript/", import.meta.url);
if (!process.argv.includes("--check")) mkdirSync(notices, { recursive: true });
for (const name of ["LICENSE", "NOTICE"]) {
  const source = readFileSync(new URL("../node_modules/assemblyscript/" + name, notices));
  const file = new URL(name, notices);
  if (process.argv.includes("--check")) deepStrictEqual(readFileSync(file), source);
  else writeFileSync(file, source);
}
