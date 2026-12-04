// Throwaway research probe: no daemon, provider, test runner or store is opened.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";
import vm from "node:vm";

const revision = process.argv[2] ?? "HEAD";
const source = (path) => revision === "WORKTREE"
  ? readFileSync(path, "utf8")
  : execFileSync("git", ["show", `${revision}:${path}`], { encoding: "utf8" });
// Execute production function bodies unchanged after stripping types/imports.
// Dependencies are supplied explicitly, so no transitive product side effects run.
function load(path, dependencies, names) {
  const js = stripTypeScriptTypes(source(path))
    .replace(/^import\s[\s\S]*?;\n/gm, "")
    .replace(/^export\s*\{[^}]*\};?\n/gm, "")
    .replace(/^export /gm, "");
  const context = vm.createContext({ ...dependencies });
  return new vm.Script(`${js}\n;({${names.join(",")}})`, { filename: path }).runInContext(context);
}
const table = load("src/cli/wait/commit-table.ts", {}, ["COMMIT_LOOPS", "COMMIT_PROBE_MIN_MS", "COMMIT_PROBE_MAX_MS"]);
const decision = load("src/cli/wait/commit-decide.ts", table,
  ["decideCommit", "commitUntil", "commitPauseMs", "probeTimeoutMs"]);
const loop = load("src/cli/wait/commit.ts", { ...table, ...decision, keptAlive: (p) => p }, ["untilCommit"]);

async function scenario(name, mode) {
  let now = 0;
  let reads = 0;
  let wakes = 0;
  let snapshots = 0;
  let pauses = 0;
  const ports = { now: () => now, pause: async (ms) => { now += ms; pauses++; } };
  const ask = load("src/cli/commit-daemon/ask.ts", { ...loop, REAL_PORTS: ports }, ["wakeCommit"]);
  const empty = { keyed: [], rows: [], records: new Map(), closureNotStored: new Set(), done: false };
  const afterWake = { ...empty, done: true, keyed: [{ ref: { path: "test/a.test.ts" }, at: { key: "k" } }] };
  const steps = load("src/cli/proof-green-steps.ts", {
    ...ask,
    withStores: async (_dir, body) => body(null),
    daemonListing: () => {
      snapshots++;
      return mode === "bind-on-wake" && wakes > 0 ? afterWake : empty;
    },
    compare: (a, b) => a.localeCompare(b),
  }, ["wokenListing"]);
  const daemons = {
    commitWake: async () => { wakes++; return 1; },
    commitRead: async () => {
      reads++;
      return { setup: { phase: "ready" }, asks: [], wakesEnded: mode === "wake-in-flight" ? 0 : 1 };
    },
  };
  const result = await steps.wokenListing({
    commonDir: "unused", tree: "unused", treeId: "unused", by: 600_000,
    input: { daemons, named: new Set(["test/a.test.ts"]) },
  });
  if (mode === "wake-in-flight") {
    assert.equal(now, 600_000);
    assert.equal(result.keyed.length, 0);
  } else {
    assert.equal(now, 0);
    assert.equal(pauses, 0);
    assert.equal(wakes, 1);
    assert.equal(reads, 1);
    assert.equal(snapshots, 2);
    assert.equal(result.keyed.length, mode === "bind-on-wake" ? 1 : 0);
  }
  console.log(JSON.stringify({ revision, name, budgetMs: 600_000, virtualElapsedMs: now,
    wakeCalls: wakes, daemonReads: reads, listingReads: snapshots, pauses,
    keyedFiles: result.keyed.length, listingDone: result.done }));
}
await scenario("completed wake but pools still full", "full");
await scenario("pool binds during wake", "bind-on-wake");
await scenario("wake remains in flight until deadline", "wake-in-flight");
