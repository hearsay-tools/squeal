// The used-store cells' project: gen-project.mjs's modules and import tree, with test files
// that read, load and list what a real repository's do. The store's large rows then come
// from Squeal's own recording of a real run, so both backends compute keys from them:
//   test_files.closure_paths  a catalogue of dynamic imports no test calls, plus a pack
//   observedModules.*         a pack of CommonJS units Node itself loads
//   observed.*                JSON records each test file reads
//   observedDirect.*          every tenth test file starts a Node process that loads a pack
// Two test files ask for odd names, as a test that fakes another system does (ODD_NAMES);
// the `used-plain` shape leaves these out.
// Everything is under lib/, which the scripted session never edits.
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

/** How many of each lib/ file exist, and how many one test file uses. */
export const LIB = {
  variants: 16,
  units: process.env.SHAPE === "large" ? { count: 500, each: 285 } : { count: 400, each: 220 },
  rules: process.env.SHAPE === "large" ? { count: 1000, each: 510 } : { count: 700, each: 340 },
  records: { count: 200, each: 72 },
};
/** Every test file i with i % CHILD_EVERY === CHILD_AT starts a Node process. */
export const CHILD_EVERY = 10;
/** Cases in each test file: with the file itself 18 checks, 46,000 in a full-size worktree. */
export const USED_CASES = 17;
const CHILD_AT = 9;
/** Recorded names a real repository had: a Windows path on POSIX, and files of a nested `.git`. */
export const ODD_NAMES = [
  "C:\\Users\\someone\\x",
  "lib/nested/.git/HEAD",
  "lib/nested/.git/config",
];
/** The test files that ask for ODD_NAMES. */
export const ODD_FILES = [3, 28];

const pad = (n, width = 4) => String(n).padStart(width, "0");
const unit = (k) => `lib/native/measurements/conversion-table-${pad(k)}.cjs`;
const rule = (k) => `lib/catalogue/regional/price-band-rules-${pad(k)}.ts`;
const record = (k) => `lib/records/archive/ledger-snapshot-${pad(k)}.json`;
const pick = ({ count, each }, start) =>
  Array.from({ length: each }, (_, k) => (start + k) % count);
const recordsOf = (i) => pick(LIB.records, i * 7);

/** Files under lib/, by path: the same bytes on every call. */
export function libFiles() {
  const files = new Map();
  for (let k = 0; k < LIB.units.count; k++)
    files.set(unit(k), `module.exports = { id: ${k}, convert: (x) => x + ${k} };\n`);
  for (let k = 0; k < LIB.rules.count; k++)
    files.set(
      rule(k),
      `export const BAND_${k} = ${k};\n\nexport function band${k}(x: number): number {\n  return x + BAND_${k};\n}\n`,
    );
  for (let k = 0; k < LIB.records.count; k++)
    files.set(record(k), `${JSON.stringify({ id: k, amounts: [k, k * 2, k * 3] })}\n`);
  for (let v = 0; v < LIB.variants; v++) {
    const units = pick(LIB.units, v * 25).map((k) => `  require("../../${unit(k)}"),`);
    files.set(`lib/packs/pack-${pad(v, 2)}.cjs`, `module.exports = [\n${units.join("\n")}\n];\n`);
    const rules = pick(LIB.rules, v * 43).map(
      (k) => `    import("../../${rule(k).replace(/ts$/, "js")}"),`,
    );
    files.set(
      `lib/indexes/catalogue-${pad(v, 2)}.ts`,
      `export const RULES = ${LIB.rules.each};\n\nexport function catalogue(): Promise<unknown[]> {\n  return Promise.all([\n${rules.join("\n")}\n  ]);\n}\n`,
    );
  }
  return files;
}

/** Test file i: `cases` cases of about 1 ms, the first four on what it loads and reads. */
export function usedTest(i, cases, expected, oddNames = true) {
  const v = pad(i % LIB.variants, 2);
  const child = i % CHILD_EVERY === CHILD_AT;
  const odd = oddNames && ODD_FILES.includes(i);
  const ids = recordsOf(i);
  const bodies = [
    `expect(pack.length).toBe(${LIB.units.each});`,
    `expect([RULES, typeof catalogue]).toEqual([${LIB.rules.each}, "function"]);`,
    `const sum = ${JSON.stringify(ids)}\n      .map((k) => \`lib/records/archive/ledger-snapshot-\${String(k).padStart(4, "0")}.json\`)\n      .map((path) => JSON.parse(readFileSync(path, "utf8")).id)\n      .reduce((a, b) => a + b, 0);\n    expect(sum).toBe(${ids.reduce((a, b) => a + b, 0)});`,
    child
      ? `const out = execFileSync(process.execPath, ["lib/packs/pack-${v}.cjs"], { encoding: "utf8" });\n    expect(out).toBe("");`
      : odd
        ? `expect(${JSON.stringify(ODD_NAMES)}.map((path) => existsSync(path))).toEqual([false, false, false]);`
        : "",
  ];
  const text = Array.from({ length: cases }, (_, x) =>
    [
      `  it("case ${x}", () => {`,
      "    spin(1);",
      `    expect(f${i}(${x})).toBe(${expected(i, x)});`,
      ...(bodies[x] ? [`    ${bodies[x]}`] : []),
      "  });",
    ].join("\n"),
  ).join("\n");
  const fsNames = odd ? "existsSync, readFileSync" : "readFileSync";
  return `${child ? 'import { execFileSync } from "node:child_process";\n' : ""}import { ${fsNames} } from "node:fs";
import { describe, expect, it } from "vitest";
import { catalogue, RULES } from "../lib/indexes/catalogue-${v}.js";
import pack from "../lib/packs/pack-${v}.cjs";
import { f${i} } from "../src/m${i}.js";

function spin(ms: number): number {
  const end = performance.now() + ms;
  let n = 0;
  while (performance.now() < end) n++;
  return n;
}

describe("m${i}", () => {
${text}
});
`;
}

/** Turns a project gen-project.mjs just wrote into the used-store shape. */
export function writeUsedShape(dir, count, cases, expected, oddNames = true) {
  if (cases < 4) throw Error("the used shape needs at least 4 cases per file");
  for (const name of [
    "native/measurements",
    "catalogue/regional",
    "records/archive",
    "packs",
    "indexes",
  ])
    mkdirSync(join(dir, "lib", name), { recursive: true });
  for (const [path, text] of libFiles()) writeFileSync(join(dir, path), text);
  for (let i = 0; i < count; i++)
    writeFileSync(join(dir, `test/m${i}.test.ts`), usedTest(i, cases, expected, oddNames));
  // Vite would inline the packs; a real repository's native loads come from Node.
  writeFileSync(
    join(dir, "vitest.config.ts"),
    "export default { test: { server: { deps: { external: [/\\/lib\\/packs\\/[^/]*\\.cjs$/] } } } };\n",
  );
}
