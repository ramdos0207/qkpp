// Expose the exact named functions used by the official dispatcher, with
// only their parameter indices rebound for the standalone browser compiler.
import { readFile, writeFile } from "node:fs/promises";

const file = new URL("assembly/main.ts", import.meta.url);
const target = new URL(
  "../frontend/src/rules/system-parts.json",
  import.meta.url,
);
const input = await readFile(file, "utf8");

function fn(name) {
  const start = input.indexOf("function " + name + "(");
  if (start < 0) throw new Error("AssemblyScript function missing: " + name);
  const end = input.indexOf("\n}", start);
  if (end === -1) throw new Error("Incomplete function " + name);
  return input.slice(start, end + 2);
}

const constants = input.match(/^const (?:OK|CLEAR) = .*$/gm).join("\n");
const publicValue = input.match(/^function fact\(.*$/m)[0];
const publicArgument = input.match(/^function arg\(.*$/m)[0];
const comments = {
  dealAll: "0は全札配り、1〜54は各席に配る枚数です。",
  diamondStart:
    "arg(0)は通常の先手、arg(1)はダイヤの3の持ち主（不在なら-1）、arg(2)は人数です。先手の席を0から数えて返します。",
  exchange:
    "arg(0)は上位者の順位から1を引いた値、arg(1)は人数です。交換する枚数を0〜54で返します。",
  draw: "ドロー可能なら1。手番に1枚までです。局面による制限はforbid()でも追加できます。",
  refill: "山札の補充方法です。0で補充なし、1で古い順、2でシャッフルします。",
  passLock: "1でパスした人は場が流れるまで休み、0ですぐに再参加できます。",
  penalty: "arg(0)は誤宣言に使った枚数です。引く枚数を0〜128で返します。",
  firstWin: "手番の後、arg(0)は今回の上がり、arg(1)は上がった人数、arg(2)は残り人数、arg(3)は操作の種類、arg(4)は操作数。1で終局します。",
  give: "arg(0〜3)は次の席、前の席、場を出した人、1人飛ばして次の席。arg(4)は自分の席。席は1から数え、渡せないときは0です。",
  discard: "arg(0)は手札枚数、arg(1)はドロー済み、arg(2)は場の枚数、arg(3)は人数、arg(4)は自分の席（1から）。1で捨てられます。",
  exchangeOrder: "arg(0)にA=1からX=14までの札の値が届きます。交換時の強さを0〜255で返します。高いほど強い札です。",
  sameCount: "場の枚数と違う場合に拒否します。",
  jokerCut: "Xの1枚出しだけで場を流します。",
  numberOrder: "通常時は大きい数、革命中は小さい数で返します。",
  numberKind: "数の種類を選びます。1は素数、2は半素数、4は合成数です。",
  factors: "式が正しければ受理します。式がなければ判定を変えません。",
  cut57: "式なしで57を出したときは受理し、場を流します。",
  revolution1729: "式なしで1729を出したときは受理し、革命を起こします。",
  classicGroups:
    "同じ数字の組なら、強さを16ビット左にずらして受理に足します。GROUPは階段の判定に回します。",
  stairs: "階段なら開始位置に16を足し、16ビット左にずらして受理に足します。",
  classicOrder:
    "場と強さを比較します。ORDERを返すとスペードの3の判定に回せます。",
  spade3: "場のXにスペードの3を返すと場が流れます。",
  cut8: "強さ5（8）が組や階段の中にあれば場を流します。",
  classicRevolution: "同数4枚以上、階段5枚以上で革命します。",
};

const fragments = Object.fromEntries(
  Object.entries(comments).map(([name, description]) => {
    const policy = Object.keys(comments).indexOf(name) < Object.keys(comments).indexOf("sameCount");
    const body = fn(name).replace(/param\((4|7|8|15|16|17|18)\)/g, "param(0)");
    const prior = body.includes("(prior: i32)");
    const extras = [];
    if (body.includes("fact(")) extras.push(publicValue);
    if (body.includes("arg(")) extras.push(publicArgument);
    if (body.includes("strength(")) extras.push(fn("strength"));
    if (!policy) extras.unshift(constants);
    const preface = "// " + description;
    const expr = "  return " + name + "(" + (prior ? "get(25, 0)" : "") + ")";
    const head = policy
      ? "export function rule(): i32 { return 0 }\n\nexport function policy(): i32 {"
      : "export function rule(): i32 {";
    const fragment = [
      preface,
      ...extras,
      body,
      [head, expr, "}"].join("\n"),
    ].join("\n\n");
    return [name, fragment];
  }),
);
const generated = JSON.stringify(fragments, null, 2) + "\n";
if (process.argv.includes("--check")) {
  if ((await readFile(target, "utf8")) !== generated)
    throw new Error(
      "Run npm --prefix rules run build to update the official parts.",
    );
} else await writeFile(target, generated);
