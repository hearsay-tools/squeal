#!/usr/bin/env node

import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";

// 032-750: 8.38, 8.29 and 8.26 minutes of serial tests across ten candidate runs.
// Libtest accepts any of the positive filters. A new module outside them goes to rest.
const live = "service::faults::hooks_test::driver::boundary::live::";
const boundary = ["first_part", "busy", "waited", "reread"].map((name) => `${live}${name}::`);
const state = ["registration::", "journal::", "remote::"];
const prefixes = [...boundary, ...state];
const parts = { boundary, state, rest: prefixes.flatMap((prefix) => ["--skip", prefix]) };

const targets = ["store_and_engine", "hooks_and_settlement", "daemon_service", "hook_protocol"];
const args = [
  "test",
  "--locked",
  "-j",
  "2",
  "-p",
  "squeal-daemon",
  "--features",
  "dev-harness",
  "--lib",
  ...targets.flatMap((target) => ["--test", target]),
  "--",
  "--ignored",
  "--test-threads=1",
  "--skip",
  "launch::process::real_scope_",
  "--skip",
  "dev_hook::pair::respond",
  "--skip",
  "kit::",
];

function list(filters) {
  const output = execFileSync("cargo", [...args, ...filters, "--list"], {
    encoding: "utf8",
    stdio: ["ignore", "pipe", "inherit"],
  });
  const names = output
    .split("\n")
    .filter((line) => line.endsWith(": test"))
    .map((line) => line.slice(0, -6));
  assert(names.length, `empty clone-daemon selection: ${filters.join(" ")}`);
  return names;
}

function check() {
  const path = new URL("../.github/workflows/rust-parity.yml", import.meta.url);
  const job = readFileSync(path, "utf8").split("\n  clone-daemon:\n")[1]?.split("\n    steps:")[0];
  // Check the whole matrix, not just its part row: exclusions could also lose tests.
  const matrix = job?.split("\n      matrix:\n")[1]?.trim();
  assert.equal(
    matrix,
    `pair: [floor-first, dev-first]\n        part: [${Object.keys(parts).join(", ")}]`,
    "clone-daemon matrix changed",
  );

  const unsplit = list([]);
  const all = new Set(unsplit);
  assert.equal(all.size, unsplit.length, "duplicate name in unsplit list");
  const seen = new Set();
  const counts = [];
  for (const [part, filters] of Object.entries(parts)) {
    const names = list(filters);
    for (const name of names) {
      assert(all.has(name), `${part}: unexpected test ${name}`);
      assert(!seen.has(name), `${part}: duplicate test ${name}`);
      seen.add(name);
    }
    counts.push(`${part} ${names.length}`);
  }
  for (const name of all) assert(seen.has(name), `missing test ${name}`);
  // A deleted prefix would otherwise silently shift its entire cost to rest.
  assert.equal(prefixes.length, 7, "expected the seven measured module prefixes");
  assert.equal(new Set(prefixes).size, prefixes.length, "duplicate module prefix");
  for (const prefix of prefixes) {
    assert(
      [...all].some((name) => name.startsWith(prefix)),
      `empty module prefix ${prefix}`,
    );
  }
  console.log(`clone-daemon shards cover ${all.size} tests exactly (${counts.join(", ")})`);
}

const [, , mode, part] = process.argv;
if (mode === "--run" && Object.hasOwn(parts, part)) {
  const result = spawnSync("cargo", [...args, ...parts[part]], {
    stdio: "inherit",
    env: { ...process.env, SQUEAL_BIN: resolve("target/debug/squeal") },
  });
  if (result.error) throw result.error;
  process.exitCode = result.status ?? 1;
} else if (mode === undefined) {
  check();
} else {
  throw new Error(`expected no arguments or --run ${Object.keys(parts).join("|")}`);
}
