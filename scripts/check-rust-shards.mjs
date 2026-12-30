#!/usr/bin/env node

import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";

// The jobs of rust-parity.yml that run one list of Rust tests in several parts side by side.
// Libtest accepts any of the positive filters. A new module outside them goes to rest.
const live = "service::faults::hooks_test::driver::boundary::live::";
const jobs = {
  // 032-750: boundary and rest had 8.4 and 8.3 minutes of serial tests across ten candidate runs.
  // In three runs at beta.233's code, registration had about 8 and state about 6.
  "clone-daemon": {
    parts: {
      boundary: ["first_part", "busy", "waited", "reread"].map((name) => `${live}${name}::`),
      registration: ["registration::"],
      state: ["journal::", "remote::"],
    },
    args: [
      ...["-p", "squeal-daemon", "--features", "dev-harness", "--lib"],
      ...["--test", "store_and_engine", "--test", "hooks_and_settlement"],
      ...["--test", "daemon_service", "--test", "hook_protocol"],
      // Worktrees that share results, on a real runner host (032-1130, 032-1230).
      ...["--test", "registration_hosted"],
      ...["--", "--ignored", "--test-threads=1"],
      ...["--skip", "launch::process::real_scope_"],
      ...["--skip", "dev_hook::pair::respond"],
      ...["--skip", "kit::"],
      // random-hunt.yml runs it, for as long as a review wants.
      ...["--skip", "hunt::"],
    ],
  },
  // 8.7, 9.4 and 9.0 minutes of tests, from the time of each test in a run at beta.233's code,
  // two at a time.
  engine: {
    parts: {
      remote: ["remote::", "walks_again::", "contract::", "discovery::"],
      files: [
        ...["globs::", "own_tests::", "own_names::", "own_folders::", "open_modules::"],
        ...["missed_imports::", "first_folders::", "first_run::", "rests::"],
        ...["linked_writes::", "linked_saves::", "linked_undone::", "linked_loads::"],
      ],
    },
    args: [
      ...["-p", "squeal-engine", "--lib"],
      ...["--test", "assembly", "--test", "keying", "--test", "outcomes"],
      ...["--test", "live", "--test", "terminal", "--test", "peer"],
      ...["--", "--ignored", "--test-threads=2"],
    ],
  },
};

const [, , name, mode, part] = process.argv;
assert(Object.hasOwn(jobs, name), `expected one of ${Object.keys(jobs).join("|")}`);
const prefixes = Object.values(jobs[name].parts).flat();
const parts = { ...jobs[name].parts, rest: prefixes.flatMap((prefix) => ["--skip", prefix]) };
const args = ["test", "--locked", "--no-fail-fast", "-j", "2", ...jobs[name].args];

function list(filters) {
  const output = execFileSync("cargo", [...args, ...filters, "--list"], {
    encoding: "utf8",
    stdio: ["ignore", "pipe", "inherit"],
  });
  const names = output
    .split("\n")
    .filter((line) => line.endsWith(": test"))
    .map((line) => line.slice(0, -6));
  assert(names.length, `empty ${name} selection: ${filters.join(" ")}`);
  return names;
}

function check() {
  const path = new URL("../.github/workflows/rust-parity.yml", import.meta.url);
  const job = readFileSync(path, "utf8").split(`\n  ${name}:\n`)[1]?.split("\n    steps:")[0];
  // Check the whole matrix, not just its part row: exclusions could also lose tests.
  const matrix = job?.split("\n      matrix:\n")[1]?.trim();
  assert.equal(
    matrix,
    `pair: [floor-first, dev-first]\n        part: [${Object.keys(parts).join(", ")}]`,
    `${name} matrix changed`,
  );

  const unsplit = list([]);
  const all = new Set(unsplit);
  assert.equal(all.size, unsplit.length, "duplicate name in unsplit list");
  const seen = new Set();
  const counts = [];
  for (const [part, filters] of Object.entries(parts)) {
    const names = list(filters);
    for (const test of names) {
      assert(all.has(test), `${part}: unexpected test ${test}`);
      assert(!seen.has(test), `${part}: duplicate test ${test}`);
      seen.add(test);
    }
    counts.push(`${part} ${names.length}`);
  }
  for (const test of all) assert(seen.has(test), `missing test ${test}`);
  // A renamed module would otherwise silently shift its entire cost to rest.
  assert.equal(new Set(prefixes).size, prefixes.length, "duplicate module prefix");
  for (const prefix of prefixes) {
    assert(
      [...all].some((test) => test.startsWith(prefix)),
      `empty module prefix ${prefix}`,
    );
  }
  console.log(`${name} shards cover ${all.size} tests exactly (${counts.join(", ")})`);
}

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
