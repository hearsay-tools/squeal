// Throwaway diagnostic probe. No test runner, repository mutation, or suite execution.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { cpus, loadavg } from "node:os";
import { resolve, dirname } from "node:path";
import { pathToFileURL } from "node:url";

const load = loadavg();
if (load[0] > cpus().length) {
  console.log(JSON.stringify({ verdict: "skipped", load, cpus: cpus().length }));
  process.exit(0);
}
const entry = resolve(process.argv[2]);
const { expect } = await import(pathToFileURL(entry).href);
const vitest = JSON.parse(readFileSync(resolve(dirname(entry), "../package.json"), "utf8"));
const root = resolve(import.meta.dirname, "../../../../../..");
const read = (path) => readFileSync(resolve(root, path), "utf8");
const pkg = JSON.parse(read("package.json"));
const example = "test/synthetic.test.ts";
const cases = [
  ["unit-isolation", 105, { offenders: [`${example} -> test/synthetic-helper.ts`] },
    ["vitest.config.ts", "HOOKED", "test/unit-cleanup.ts"]],
  ["ci-shard", 312, { reading: [example], pins: new Map() },
    [".github/workflows/ci.yml", "SHARD_ARGS", "--pin"]],
  ["ci-shard", 314, { reading: [], pins: new Map([[example, 1]]) },
    [".github/workflows/ci.yml", "SHARD_ARGS", "--pin"]],
  ["version-sensitive", 137, { TESTS: [example], readsVersion: () => true, selected: () => false },
    ["test/version-sensitive.txt", "# Exempt:"]],
  ["version-sensitive", 143, { missing: [example] },
    ["test/version-sensitive.txt", "# Exempt:"]],
  ["version-sensitive", 149, { stale: [example] },
    ["test/version-sensitive.txt", "# Exempt:"]],
  ["version-sensitive", 176, { ENTRIES: [example], TESTS: [], matches: () => false },
    ["test/version-sensitive.txt", "# Exempt:"]],
  ["version-sensitive", 202, { named: ["test/synthetic-helper.ts"], HEADER: "" },
    ["test/version-sensitive.txt", "# Exempt:"]],
];
console.log(JSON.stringify({ node: process.version, squeal: pkg.version, vitest: vitest.version, load, cpus: cpus().length }));
for (const [name, line, values, tokens] of cases) {
  const file = `test/${name}.test.ts`;
  const statement = read(file).split("\n")[line - 1].trim();
  assert.match(statement, /^expect\(.+\)\.toEqual\(\[\]\);$/);
  let caught;
  try {
    new Function("expect", ...Object.keys(values), statement)(expect, ...Object.values(values));
  } catch (error) {
    caught = error;
  }
  assert.equal(caught?.name, "AssertionError");
  const payload = { message: caught.message, actual: caught.actual, expected: caught.expected };
  const absent = tokens.filter((token) => !JSON.stringify(payload).includes(token));
  assert.deepEqual(absent, tokens);
  console.log(JSON.stringify({ source: `${file}:${line}`, statement, ...payload, absent }));
}
console.log("REPRODUCED: all 8 source assertions omit the requested remediation tokens from their error payloads.");
