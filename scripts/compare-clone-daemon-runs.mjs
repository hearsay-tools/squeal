#!/usr/bin/env node

// Compare two Rust parity run IDs or two saved `gh run view ID --log` files.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { stripVTControlCharacters } from "node:util";

function read(input) {
  if (!/^\d+$/.test(input)) return readFileSync(input, "utf8");
  return execFileSync("gh", ["run", "view", input, "--log"], {
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
  });
}

function results(input) {
  const tests = new Map();
  const pending = new Map();
  const counts = new Map();
  for (const line of stripVTControlCharacters(read(input)).split(/\r?\n/)) {
    const match = line.match(/^(Clone daemon \(([^,]+), [^)]+\))\t[^\t]*\t\S+ (.*)$/);
    if (!match) continue;
    const [, job, pair, output] = match;
    // Serial libtest may print diagnostics after the ellipsis and the verdict later.
    const start = output.match(/^test (\S+) \.\.\.(?: (.*))?$/);
    if (start) {
      assert(!pending.has(job), `${input}: missing verdict for ${pending.get(job)}`);
      pending.set(job, start[1]);
    }
    const verdict = (start ? (start[2] ?? "") : output)
      .trim()
      .match(/^(ok|FAILED|ignored)(?:, .*)?$/);
    if (!verdict || !pending.has(job)) continue;
    const key = `${pair}\t${pending.get(job)}`;
    const values = tests.get(key) ?? [];
    values.push(verdict[1].toLowerCase());
    tests.set(key, values);
    counts.set(pair, (counts.get(pair) ?? 0) + 1);
    pending.delete(job);
  }
  assert(!pending.size, `${input}: missing verdict for ${[...pending.values()].join(", ")}`);
  for (const pair of ["floor-first", "dev-first"]) {
    assert(counts.has(pair), `${input}: no Clone daemon results for ${pair}`);
    console.log(`${input}: ${pair} ${counts.get(pair)}`);
  }
  return tests;
}

function describe(values = []) {
  return `${values.length}:${values.sort().join(",")}`;
}

assert.equal(process.argv.length, 4, "usage: node scripts/compare-clone-daemon-runs.mjs OLD NEW");
const before = results(process.argv[2]);
const after = results(process.argv[3]);
const keys = new Set([...before.keys(), ...after.keys()]);
let differences = 0;
for (const key of keys) {
  const a = describe(before.get(key));
  const b = describe(after.get(key));
  if (a === b) continue;
  console.log(`${key}\t${a} -> ${b}`);
  differences++;
}
console.log(`compared ${keys.size} pair/test entries; differences=${differences}`);
process.exitCode = differences ? 1 : 0;
