import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { deepStrictEqual } from "node:assert";
import { compile } from "../frontend/src/rules/events/compile.js";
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

const { compileBot } = await import("../frontend/src/rules/events/compile-bot.js");
const botSource = (id) => readFileSync(new URL("bots/" + id + ".ts", import.meta.url), "utf8");
const bots = {};
for (const id of ["general", "family", "prime"])
  bots[id] = await compileBot(botSource(id), botSource("sdk"));
const botFile = new URL("bots.json", import.meta.url);
const built = JSON.stringify(bots, null, 2) + "\n";
if (process.argv.includes("--check"))
  deepStrictEqual(readFileSync(botFile, "utf8"), built);
else writeFileSync(botFile, built);
